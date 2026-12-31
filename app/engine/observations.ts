import type { Finding } from './adapters/contract.ts'
import type { Row } from './types.ts'
import { originLabel } from './catalog.ts'

// Use a union of keys over the actual observations. A field that changed
// once is relevant, but a particular transition is only an example.
export function changedFields(rows: Row[]) {
  const keys = new Set<string>()
  let example = ''
  for (const { before, after } of rows) {
    if (
      typeof before !== 'object' ||
      !('record' in before) ||
      typeof after !== 'object' ||
      !('record' in after)
    )
      return
    const a = before.record,
      b = after.record
    for (const key of new Set([...Object.keys(a), ...Object.keys(b)])) {
      const from = Object.hasOwn(a, key) ? JSON.stringify(a[key]) : 'absent'
      const to = Object.hasOwn(b, key) ? JSON.stringify(b[key]) : 'absent'
      if (from === to) continue
      keys.add(key)
      if (!example) example = key + ' changed from ' + from + ' to ' + to
    }
  }
  if (example) return { keys: [...keys], example }
}

export function coverageGroups(findings: Finding[]) {
  return [undefined, 'Test', 'Example', 'Tooling']
    .map((kind) => {
      const rows = findings.filter((f) => originLabel(f.path) === kind)
      return {
        name: kind ? kind + ' files' : 'Other source files',
        rows,
        unknown: rows.filter((f) => f.tier === 'unchecked').length,
      }
    })
    .filter((g) => g.rows.length)
}
