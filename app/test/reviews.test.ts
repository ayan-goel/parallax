import test from 'node:test'
import assert from 'node:assert/strict'
import { Store } from '../server/store.ts'
import { demo, refresh } from '../server/reviews.ts'
import { decide, retire, status } from '../engine/review.ts'
import { verified } from '../server/github.ts'
import { createHmac } from 'node:crypto'

test('a reviewer can prevent the boundary regression and protect an intended change after merge', async () => {
  const db = new Store(':memory:')
  const s = db.load('x', 'checkout')
  await demo(s, 'start')
  let pr = s.reviews[0]
  const vote = {
    number: 42,
    head: pr.head,
    index: 0,
    file: 0,
    reason: 'Keep the old shipping fee at equality',
    decision: 'Bug' as const,
  }
  assert.throws(() => decide(s, vote, 'Mira', 'bad'))
  decide(s, vote, 'You', 'first')
  await refresh(s, pr)
  assert.equal(status(pr), 'Changes requested')
  assert.equal(pr.violations[0].failed, 1)
  db.save('x', s)
  const stale = db.load('x', '')
  await demo(s, 'fix')
  pr = s.reviews[0]
  assert.throws(() => decide(s, vote, 'You', 'old'))
  assert.equal(status(pr), 'Needs review')
  decide(
    s,
    { ...vote, head: pr.head, decision: 'Intended', reason: 'Reduce regular shipping by $2' },
    'You',
    'second',
  )
  assert.equal(status(pr), 'Checks passed')
  assert.equal(s.rules[0].pending, true)
  await demo(s, 'merge')
  assert.equal(status(pr), 'Merged')
  assert.equal(s.rules[0].active, true)
  db.save('x', s)
  assert.throws(() => db.save('x', stale))
  await demo(s, 'retry')
  pr = s.reviews[0]
  assert.equal(status(pr), 'Changes requested')
  assert.equal(pr.violations.find((v) => v.failed)?.id, 'first')
  assert.throws(() =>
    decide(s, { ...vote, number: 43, head: pr.head, decision: 'Intended' }, 'You', 'third'),
  )
  retire(s, 'first', 'You', 'Independent policy change')
  assert.equal(s.events[0].action, 'Retired')
  db.db.close()
})
test('webhook signature binds exact request bytes', () => {
  const data = Buffer.from('{}'),
    secret = 'only-in-this-test'
  const header = 'sha256=' + createHmac('sha256', secret).update(data).digest('hex')
  assert.ok(verified(data, header, secret))
  assert.ok(!verified(Buffer.from(' {}'), header, secret))
  assert.ok(!verified(data, '', secret))
})

test('a fully reviewed sample protects its observations without a general pass', async () => {
  const db = new Store(':memory:')
  const s = db.load('sampled', 'checkout')
  await demo(s, 'start')
  const pr = s.reviews[0]
  pr.files[0].result.sampled = true
  for (const [index] of pr.files[0].result.changes.entries()) {
    decide(
      s,
      {
        number: 42,
        head: pr.head,
        index,
        file: 0,
        reason: 'Keep this observed price',
        decision: 'Intended',
      },
      'You',
      'price-' + index,
    )
  }
  assert.equal(status(pr), 'Samples reviewed')
  const { closeReview } = await import('../engine/review.ts')
  closeReview(s, pr, true, 'GitHub')
  assert.equal(
    s.rules.every((r) => r.active),
    true,
  )
  db.db.close()
})
