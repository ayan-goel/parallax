import test from 'node:test'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import express from 'express'
import { tourRoutes } from '../server/tour.ts'
import { Store } from '../server/store.ts'
import { originalRate, question } from '../engine/tour.ts'
import { exportVersion } from '../engine/rules.ts'

// Synthetic arithmetic makes a canned payment or a client-provided result fail this test.
const source = `function EmiCalculator() {
  const calculateEMI = () => {
    const annualRate = Number(interestRate)
    ${originalRate}
    setEmiOutput({emi: Number(loanAmount)*R + Number(tenureMonths)})
  }
}`
async function setup(t: test.TestContext, content: string | null = source) {
  const db = new Store(':memory:')
  const app = express()
  app.use(express.json())
  let reads = 0
  tourRoutes(app, db, (req) => req.get('x-viewer')!, {
    digest: createHash('sha256').update(source).digest('hex'),
    read: async () => {
      reads++
      if (content === null) throw Error('test outage')
      return content
    },
  })
  app.use(((e, req, res, next) =>
    res.status(400).json({ error: e.message })) as express.ErrorRequestHandler)
  const server = app.listen(0, '127.0.0.1')
  await once(server, 'listening')
  t.after(() => {
    server.close()
    db.db.close()
  })
  const base = 'http://127.0.0.1:' + (server.address() as { port: number }).port + '/tour'
  async function send(id = '', body?: object, who = 'one') {
    const response = await fetch(base + (id ? '/' + id : ''), {
      method: body ? 'POST' : 'GET',
      headers: { 'content-type': 'application/json', 'x-viewer': who },
      body: JSON.stringify(body),
    })
    return { status: response.status, ...(await response.json()) }
  }
  return { send, reads: () => reads }
}

test('connect, review the form, save one exact payment and detect a changed rate on a separate copy', async (t) => {
  const { send, reads } = await setup(t)
  const start = await send('', {})
  assert.equal(start.stage, 'ask')
  const { id } = start
  assert.ok((await send(id, undefined, 'another')).error)
  const draft = await send(id, { version: start.version, action: 'ask', question })
  assert.equal(draft.stage, 'review')
  assert.equal(draft.outcome, undefined)
  assert.deepEqual(draft.plan.state, { loanAmount: '100000', interestRate: '8', tenureMonths: '60' })
  const approve = { version: draft.version, action: 'run', approved: true }
  assert.ok((await send(id, { ...approve, approved: false })).error)
  assert.ok((await send(id, { ...approve, action: 'save', reason: 'too early' })).error)
  assert.ok((await send(id, { ...approve, plan: { state: { loanAmount: '1000' } } })).error)
  const tested = await send(id, approve)
  assert.equal(tested.stage, 'tested', tested.error)
  assert.equal(tested.outcome.value, 100000 * (8 / 12 / 100) + 60)
  assert.equal(tested.space, undefined)
  const save = { version: tested.version, action: 'save', reason: 'Keep the quote consistent' }
  assert.ok((await send(id, { ...save, expected: 0 })).error)
  assert.ok((await send(id, { ...save, reason: '   ' })).error)
  const parallel = await Promise.all([send(id, save), send(id, save)])
  assert.deepEqual(parallel.map((r) => r.status).sort(), [200, 400])
  const saved = parallel.find((r) => r.status === 200)
  assert.equal(saved.stage, 'saved', saved.error)
  assert.ok((await send(id, save)).error)
  const reloaded = await send(id)
  const rule = reloaded.space.rules[0]
  assert.equal(rule.reason, save.reason)
  assert.equal(rule.points[0].expected, tested.outcome.value)
  assert.equal(exportVersion(reloaded.space.rules), 5)
  assert.equal(reloaded.space.events[0].rule, rule.id)
  assert.deepEqual(rule.fixture.agent, draft.plan)
  const changed = await send(id, { action: 'change', version: saved.version })
  assert.equal(changed.stage, 'changed', changed.error)
  assert.equal(changed.check.id, rule.id)
  assert.equal(changed.check.checked, 1)
  assert.equal(changed.check.failed, 1)
  assert.equal(changed.check.first.actual, 100000 * 0.0067 + 60)
  const restored = await send(id, { action: 'restore', version: changed.version })
  assert.equal(restored.stage, 'restored', restored.error)
  assert.equal(restored.check.failed, 0)
  assert.deepEqual(restored.space, reloaded.space)
  assert.equal(reads(), 1)
})

test('a different question can pass the very same edit and cannot reuse an earlier consent', async (t) => {
  const { send } = await setup(t)
  const { id, version } = await send('', {})
  for (const q of [
    'How much income tax on 100000?',
    question + ' excluding fees',
    question.replace('8%', '0%'),
    question.replace('100,000', '100.001'),
    question.replace('5 years', '5 years in CA'),
  ])
    assert.ok((await send(id, { version, action: 'ask', question: q })).error)
  const before = await send(id, { version, action: 'ask', question })
  const after = await send(id, {
    version: before.version,
    action: 'ask',
    question: 'How much is the EMI on 120000 at 6% for 10 years?',
  })
  const run = { action: 'run', approved: true }
  assert.ok((await send(id, { ...run, version: before.version })).error)
  const measured = await send(id, { ...run, version: after.version })
  assert.equal(measured.outcome.value, 720)
  const saved = await send(id, { action: 'save', reason: 'Check the quote', version: measured.version })
  const changed = await send(id, { action: 'change', version: saved.version })
  assert.equal(changed.check.failed, 0)
  assert.equal(changed.check.checked, 1)
  const another = await send('', {})
  assert.notEqual(another.id, id)
  assert.equal(another.space, undefined)
  assert.equal((await send(id)).space.rules[0].id, saved.space.rules[0].id)
})

test('a changed or unavailable pinned file cannot be used as a source', async (t) => {
  const { send } = await setup(t, source + ' // different')
  assert.ok((await send('', {})).error)
  const offline = await setup(t, null)
  assert.match((await offline.send('', {})).error, /GitHub/)
})
