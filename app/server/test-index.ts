import ts from 'typescript'
import { posix } from 'node:path'
import { originLabel, type TestLink } from '../engine/catalog.ts'
import { candidates } from '../engine/adapters/module.ts'
import { pathPriority } from './tree.ts'

// An import suggests a place to look. It supplies no observation by
// itself, and a filename match is weaker than an actual relative path.
export function suggest(
  files: Map<string, string> | undefined,
  paths: string[],
  scanned: Set<string>,
): TestLink[] {
  const eligible = paths.filter((p) => !originLabel(p) && !scanned.has(p))
  const sources = new Set(eligible)
  const stem = (p: string) =>
    posix
      .basename(p)
      .replace(/\.(?:[cm]?[jt]sx?)$/, '')
      .replace(/\.(test|spec)$/, '')
      .toLowerCase()
  const byStem = new Map<string, string[]>()
  for (const path of eligible) {
    const name = stem(path)
    const group = byStem.get(name) ?? []
    group.push(path)
    byStem.set(name, group)
  }
  const hits = new Map<string, TestLink>()
  let remaining = 3000000
  function link(source: string, path: string, by: TestLink['by']) {
    if (!sources.has(source)) return
    const text = files?.get(source)
    if (files && (!text || !/(?:function\b|class\b|=>)/.test(text))) return
    const item = hits.get(source) ?? { path: source, by, tests: [] as string[] }
    if (by === 'import') item.by = 'import'
    if (!item.tests.includes(path) && item.tests.length < 8) item.tests.push(path)
    hits.set(source, item)
  }
  const tests = paths.filter((x) => originLabel(x) === 'Test').slice(0, 400)
  for (const path of tests) {
    const matches = byStem.get(stem(path))
    if (matches?.length === 1 && stem(path) !== 'index') link(matches[0], path, 'name')
    const text = files?.get(path)
    if (!text || text.length > 64000 || remaining < text.length) continue
    remaining -= text.length
    if (!/\b(?:it|test|specify|expect|assert)\b/.test(text)) continue
    for (const { fileName: spec } of ts.preProcessFile(text, true, true).importedFiles.slice(0, 24)) {
      const target = candidates(spec, path).find((s) => files!.has(s))
      if (!target) continue
      link(target, path, 'import')
      if (!/(^|\/)index\.[cm]?tsx?$/.test(target)) continue
      // One exported barrel is common. Keep the path as a lead only and
      // require the actual module to run before showing a result.
      const src = files!.get(target)!
      if (src.length > 32000 || src.length > remaining) continue
      remaining -= src.length
      for (const sub of src.matchAll(/export\s+(?:\*|\{[^}]*\})\s+from\s*['"]([^'"]+)['"]/g)) {
        const value = candidates(sub[1], target).find((s) => files!.has(s))
        if (value && stem(value) !== 'index') link(value, path, 're-export')
      }
    }
  }
  const rank = (s: TestLink) =>
    (s.by === 'import' ? 22 : s.by === 're-export' ? 3 : 0) +
    Math.min(s.tests.length, 6) * 2 +
    pathPriority(s.path)
  return [...hits.values()]
    .sort((a, b) => rank(b) - rank(a) || a.path.localeCompare(b.path, 'en'))
    .slice(0, 6)
}
