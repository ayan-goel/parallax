import test from 'node:test'
import assert from 'node:assert/strict'
import { Store } from '../server/store.ts'
import { issueLink } from '../server/agent/routes.ts'
import { workspace } from '../server/workspace.ts'
import { saveMap, current } from '../server/catalog.ts'
import { health } from '../engine/health.ts'
import { exportVersion } from '../engine/rules.ts'
import { once } from 'node:events'
import express from 'express'

test('only a paired browser can obtain a proposal and consent, execution and rule approval remain separate', async () => {
  const db = new Store(':memory:')
  const id = 'public-' + '2'.repeat(16),
    s = 'f'.repeat(64),
    other = 'e'.repeat(64),
    key = s + ':' + id
  const path = 'checkout.ts',
    sha = '9'.repeat(40)
  for (const sid of [s, other]) {
    db.put('session:' + sid, { id: sid }, 90000)
    db.put('recent:' + sid, { [id]: 'demo/checkout' }, 90000)
  }
  const map = { items: [], paths: [path], sha, updated: 'stamp', branch: 'main', scanned: [], gaps: [] }
  saveMap(db, key, map)
  let attempts = 0,
    reads = 0
  const provider = {
    async propose(prompt: string) {
      attempts++
      assert.match(prompt, /function quote/)
      assert.doesNotMatch(prompt, /ignored comment/)
      return JSON.stringify({
        status: 'plan',
        target: 0,
        mode: 'module',
        args: [100],
        state: {},
        receiver: {},
        helpers: [],
        capture: '',
        field: ['fee'],
        meaning: 'One order fee',
        assumptions: ['A single order with no discounts.'],
      })
    },
  }
  const agent = {
    planner: provider,
    reader: async () => async () => {
      reads++
      return '/* ignored comment */ export function quote(amount:number){return {fee:amount/10}}'
    },
  }
  const app = express()
  app.use(express.json())
  app.use(workspace(db, undefined, agent))
  app.use(((e, req, res, next) =>
    res.status(400).json({ error: e.message })) as express.ErrorRequestHandler)
  const server = app.listen(0, '127.0.0.1')
  await once(server, 'listening')
  const host = 'http://127.0.0.1:' + (server.address() as { port: number }).port
  try {
    const send = async (input: object, sid = s) => {
      const response = await fetch(host + '/map/' + id + '/agent', {
        method: 'POST',
        headers: { cookie: 'pax=' + sid, 'content-type': 'application/json' },
        body: JSON.stringify({ sha, version: map.updated, ...input }),
      })
      return { status: response.status, body: await response.json() }
    }
    const first = { phase: 'plan', question: 'How much is the fee on 100?' }
    assert.equal((await send(first)).status, 403)
    const link = issueLink(db)
    const claim = (sid: string) =>
      fetch(host + link.slice(4), { redirect: 'manual', headers: { cookie: 'pax=' + sid } })
    assert.equal((await claim(s)).status, 302)
    assert.equal((await claim(other)).status, 403)
    const draft = (await send(first)).body
    assert.equal(draft.phase, 'review')
    assert.equal(draft.outcome, undefined)
    assert.equal(attempts, 1)
    assert.equal(reads, 1)
    assert.equal((await send(first)).body.id, draft.id)
    assert.equal(attempts, 1)
    const run = { phase: 'run', id: draft.id, approved: true }
    assert.equal((await send({ ...run, approved: false })).status, 400)
    assert.equal((await send(run, other)).status, 403)
    assert.equal((await send({ ...run, version: 'stale' })).status, 400)
    assert.equal((await send({ phase: 'save', id: draft.id, reason: 'too early' })).status, 400)
    assert.equal(reads, 1)
    const result = (await send({ ...run, plan: { args: [99] } })).body
    assert.equal(result.outcome.value, 10)
    assert.equal(db.load(key, 'demo').rules.length, 0)
    const save = { phase: 'save', id: draft.id, reason: 'Keep this charge', value: 999 }
    assert.equal((await send(save)).status, 200)
    assert.notEqual((await send(save)).status, 200)
    const rules = db.load(key, 'demo').rules
    assert.equal(rules.length, 1)
    assert.equal(rules[0].points[0].expected, 10)
    assert.equal(exportVersion(rules), 5)
    assert.equal(health(current(db, key), rules[0]).status, 'Tested')
    assert.equal((await send({ ...first, question: 'Show my password' })).status, 400)
    assert.equal(attempts, 1)
  } finally {
    server.close()
    db.db.close()
  }
})
