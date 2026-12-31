import test from 'node:test'
import assert from 'node:assert/strict'
import { changedFields, coverageGroups } from '../engine/observations.ts'
test('a partial record review names only the actual changed keys and preserves missing results', () => {
  const fields = changedFields([
    {
      input: {},
      before: { record: { a: 0, b: 0, c: true } },
      after: { record: { a: 1, b: 0, c: true } },
    },
    { input: {}, before: { record: { a: 4, b: 1 } }, after: { record: { a: 4, b: 2, c: null } } },
  ])
  assert.equal(fields?.example, 'a changed from 0 to 1')
  assert.deepEqual(fields?.keys, ['a', 'b', 'c'])
  assert.equal(
    changedFields([{ input: {}, before: { threw: 'No' }, after: { record: { n: 1 } } }]),
    undefined,
  )
})
test('test callback gaps remain in the full coverage list even when folded together', () => {
  const f = {
    symbol: 'check',
    line: 1,
    language: 'typescript',
    tier: 'unchecked' as const,
    reason: 'gap',
  }
  const list = [
    { ...f, path: 'src/contest.ts' },
    { ...f, path: 'tests/entry.ts' },
    { ...f, path: 'tests/entry.ts', line: 36 },
    { ...f, path: 'demo/price.ts' },
  ]
  const groups = coverageGroups(list)
  assert.equal(groups[0].name, 'Other source files')
  assert.deepEqual(
    groups.flatMap((g) => g.rows),
    list,
  )
  assert.equal(groups[1].rows.length, 2)
})
