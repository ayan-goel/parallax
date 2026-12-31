import type { Reader } from './snapshot.ts'
import type { Snapshot } from '../engine/adapters/contract.ts'
import { posix } from 'node:path'

// Nearby tests supply literal inputs only. A library importing its own
// barrel may bind a uniquely named source export for a labeled replay.
export async function collect(snapshot: Snapshot, paths: string[], pkg: string, read: Reader) {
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
  // Read only the normal two-file budget, preferring the nearest tests.
  const rootTests = paths.filter((p) => /^(?:test|spec)\.[cm]?[jt]sx?$/.test(p))
  for (const p of [...new Set([...tests, ...rootTests])].slice(0, 2)) {
    try {
      snapshot.files[p] = (await read(p)).slice(0, 64000)
    } catch {
      /* No test inputs are assumed. */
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
