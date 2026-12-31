import { candidates } from '../engine/adapters/module.ts'
import ts from 'typescript'
import type { Reader } from './snapshot.ts'
import type { Snapshot } from '../engine/adapters/contract.ts'
import { posix } from 'node:path'

// Nearby tests can supply data and isolated setup steps. A library importing its own
// barrel may bind a uniquely named source export for a labeled replay.
export async function collect(
  snapshot: Snapshot,
  paths: string[],
  pkg: string,
  read: Reader,
  preferred: string[] = [],
) {
  const names = new Map<string, string[]>()
  const label = (path: string) => posix.basename(path).replace(/\.[cm]?[jt]sx?$/, '')
  for (const p of paths) {
    if (!/^src\/.*\.tsx?$/.test(p)) continue
    const stem = label(p)
    names.set(stem, [...(names.get(stem) ?? []), p])
  }
  const file = snapshot.path,
    stem = label(file),
    dir = posix.basename(posix.dirname(file))
  const tests = paths.filter(
    (p) =>
      /\.(test|spec)\.[cm]?[jt]sx?$/.test(p) &&
      (label(p).split('.')[0] === (stem === 'index' ? dir : stem) ||
        (stem === 'index' && posix.dirname(p) === posix.dirname(file))),
  )
  // Small libraries often put all examples in one root test module.
  // Prefer colocated cases. Keep the previous 128 KB text budget even
  // when an index module has a separate small test for each operation.
  const available = new Set(paths)
  const imports: string[] = []
  let remaining = 128000
  const rootTests = paths.filter((p) => /^(?:test|spec)\.[cm]?[jt]sx?$/.test(p))
  const nearby = paths
    .filter(
      (p) =>
        (/(?:^|[./])(?:spec|test)\.[cm]?[jt]sx?$/.test(p) ||
          /(?:^|\/)(?:test|tests|__tests__)\//.test(p)) &&
        p !== file,
    )
    .sort((a, b) => Number(b.split('/').includes(stem)) - Number(a.split('/').includes(stem)))
  for (const p of [...new Set([...preferred, ...tests, ...rootTests, ...nearby])]
    .filter((p) => p !== file)
    .slice(0, 12)) {
    if (remaining < 128) break
    try {
      const text = (await read(p)).slice(0, Math.min(64000, remaining))
      remaining -= text.length
      snapshot.files[p] = text
      for (const { fileName: id } of ts.preProcessFile(text, true, true).importedFiles) {
        const dep = candidates(id, p).find((v) => available.has(v))
        if (dep && !imports.includes(dep) && !snapshot.files[dep]) imports.push(dep)
      }
    } catch {
      /* No test inputs are assumed. */
    }
  }
  // Only named source files in this revision can complete a test import.
  // Never resolve a test runner, external library or local filesystem path.
  for (let at = 0; at < imports.length && at < 10; at++) {
    const p = imports[at]
    if (/(?:^|[./])(?:spec|test)\./.test(p)) continue
    try {
      const text = await read(p)
      if (text.length > 64000) continue
      snapshot.files[p] = text
      for (const { fileName: id } of ts.preProcessFile(text, true, true).importedFiles) {
        const dep = candidates(id, p).find((v) => available.has(v))
        if (dep && !imports.includes(dep) && !snapshot.files[dep]) imports.push(dep)
      }
    } catch {
      /* Report unresolved imports through the regular bundler. */
    }
  }
  snapshot.localPackages = [pkg]
  const queue = [file]
  const seen = new Set<string>()
  for (const path of queue) {
    if (seen.size >= 16) break
    if (seen.has(path)) continue
    seen.add(path)
    if (!snapshot.files[path])
      try {
        snapshot.files[path] = await read(path)
      } catch {
        continue
      }
    for (const m of snapshot.files[path].matchAll(/import\s*\{([^}]+)\}\s*from\s*['"]([@\w/-]+)['"]/g)) {
      if (m[2] !== pkg) continue
      for (const value of m[1].split(',')) {
        const match = names.get(value.trim())
        if (match?.length === 1 && !queue.includes(match[0])) queue.push(match[0])
      }
    }
  }
  return snapshot
}
