import test from 'node:test'
import assert from 'node:assert/strict'
import { commitments } from '../engine/commitments.ts'
import type { Behavior } from '../engine/catalog.ts'
import type { Rule } from '../engine/rules.ts'

const point = { input: { amount: 100, member: true }, value: 0 }
const item: Behavior = {
  path: 'fee.ts',
  name: 'fee',
  label: 'Fee',
  unit: 'usd',
  domains: { amount: { min: 0, max: 100 }, member: { values: [false, true] } },
  count: 1,
  examples: [point],
  facts: [],
  summary: 'Fee',
}
const rule: Rule = {
  id: 'price',
  owner: 'ops',
  scope: 'one',
  reason: 'Keep the fee at equality',
  created: '2026-12-30T00:00:00Z',
  decision: 'Intended',
  path: item.path,
  operation: item.name,
  unit: item.unit,
  active: true,
  source: 'previous',
  points: [{ input: { member: true, amount: 100 }, expected: 8 }],
}

test('connect a recorded answer only to active decisions for the same input and observation', () => {
  const matches = commitments(item, [rule], { point })
  assert.equal(matches[0].rule.id, 'price')
  assert.equal(matches[0].conflict, true)
  assert.match(matches[0].requirement, /\$8.00/)
  assert.equal(commitments(item, [rule], { point: { ...point, value: 8 } })[0].conflict, false)
  const other = [
    { ...rule, path: 'other.ts' },
    { ...rule, operation: 'anotherFee' },
    { ...rule, lang: 'rust' },
    { ...rule, unit: 'cents' },
    { ...rule, active: false, pending: true },
    { ...rule, fixture: { title: 'test', inputs: [point.input], symbol: 'fee', probe: 'unrelated' } },
  ]
  assert.deepEqual(commitments(item, other, { point }), [])
  assert.deepEqual(
    commitments(item, [rule], { point: { input: { member: false, amount: 100 }, value: 0 } }),
    [],
  )
})

test('a general answer links only to a matching scoped limit, never to its example alone', () => {
  const limit = { ...rule, limit: { field: 'amount', domains: item.domains } }
  assert.deepEqual(commitments(item, [rule], { field: 'amount' }), [])
  assert.deepEqual(commitments(item, [limit], { field: 'other' }), [])
  assert.equal(commitments(item, [limit], { field: 'amount' })[0].conflict, undefined)
  assert.deepEqual(commitments({ ...item, domains: {} }, [limit], { field: 'amount' }), [])
  assert.equal(commitments(item, [limit], { point: { ...point, value: 101 } })[0].conflict, true)
  assert.deepEqual(
    commitments(item, [limit], { point: { input: { amount: 101, member: true }, value: 0 } }),
    [],
  )
})

test('status and inline decisions require matching language and units', async () => {
  const { health } = await import('../engine/health.ts')
  const map = {
    branch: 'main',
    sha: 'version',
    items: [item],
    scanned: [item.path],
    paths: [item.path],
    gaps: [],
    updated: 'now',
  }
  assert.equal(health(map, { ...rule, unit: 'cents' }).status, 'Not checked')
  assert.equal(health(map, { ...rule, lang: 'rust' }).status, 'Not checked')
  assert.equal(health(map, rule).status, 'Broken')
  const differentAdapter = { ...item, language: 'other' }
  assert.equal(commitments(differentAdapter, [rule], { point }).length, 0)
  assert.equal(health({ ...map, items: [differentAdapter] }, rule).status, 'Not checked')
})
