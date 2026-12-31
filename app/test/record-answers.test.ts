import { test } from 'node:test'
import assert from 'node:assert/strict'
import { ask, type Behavior } from '../engine/catalog.ts'
import { recordQuestion, recordSummary } from '../engine/record-answer.ts'
const goal: Behavior = {
  name: 'plan',
  label: 'Plan',
  unit: 'plain',
  count: 1,
  path: 'src/goal.ts',
  facts: [],
  summary: '',
  domains: { arg1_target: { values: [50000] } },
  fixture: { literalTest: 'goal.test.ts', title: 'Test', probe: '', symbol: 'plan', inputs: [] },
  examples: [
    {
      input: { arg1_target: 50000, arg1_years: 5 },
      value: { record: { target: 50000, years: 5, contributionPerMonth: 793.05, total: 4000 } },
    },
  ],
}
test('a named result is grounded in one observed record, never a self-echo or an extrapolation', () => {
  const q = recordQuestion(goal)!
  assert.equal(q, 'What was contribution per month when target was 50000?')
  const answer = ask([goal], q)
  assert.equal(answer.tier, 'Tested')
  assert.match(answer.text, /793\.05/)
  assert.equal(answer.example, goal.examples[0])
  assert.ok(!recordSummary(goal)!.includes('{"'))
  assert.equal(ask([goal], q.replace('50000', '50000.01')).tier, 'Not checked')
  assert.equal(ask([goal], q.replace('50000', '-50000')).tier, 'Not checked')
  assert.equal(ask([goal], q.replace('?', ' next year?')).tier, 'Not checked')
  assert.equal(ask([goal, { ...goal, path: 'old.ts' }], q).tier, 'Not checked')
  assert.equal(ask([{ ...goal, examples: [...goal.examples, ...goal.examples] }], q).tier, 'Not checked')
})

test('compare the observed rates behind the same target and pin one row only after disambiguation', () => {
  const items = [
    {
      ...goal,
      examples: [2, 8].map((rate, i) => ({
        input: { arg1_target: 50000, arg1_years: 5, arg1_annualRate: rate },
        value: { record: { target: 50000, years: 5, contributionPerMonth: i ? 680.49 : 793.05 } },
      })),
    },
  ]
  const q = 'What was contribution per month when target was 50000'
  const answer = ask(items, q + '?')
  assert.equal(answer.tier, 'Tested')
  assert.equal(answer.example, undefined)
  assert.deepEqual(
    answer.alternatives?.map((v) => v.result),
    ['793.05', '680.49'],
  )
  assert.equal(ask(items, q + ' and annual rate was 8?').example?.input.arg1_annualRate, 8)
  assert.equal(ask(items, q + ' and annual rate was 2?').example?.input.arg1_annualRate, 2)
  assert.equal(ask(items, q + ' and annual rate was 7?').tier, 'Not checked')
  assert.equal(ask(items, q + ' and annual rate was 8 and annual rate was 8?').tier, 'Not checked')
  assert.equal(ask(items, q + ' and years was 6?').tier, 'Not checked')
})
