import test from 'node:test'
import assert from 'node:assert/strict'
import { once } from 'node:events'
import express from 'express'
import { Store } from '../server/store.ts'
import { workspace } from '../server/workspace.ts'
import { mapRepository, current } from '../server/catalog.ts'
import { Gateway, type AppConfig } from '../server/github.ts'
import { health } from '../engine/health.ts'

test('a trial cannot skip independent review, substitute a result, use another revision or execute a browser program', async () => {
  const db = new Store(':memory:')
  const sha = 'f'.repeat(40)
  let latest = sha
  const src = 'const base=10;export function serviceFee(amount:number){return amount / base}'
  const project = { id: '11', repo: 'shop/payment', installation: 14 }
  class Mock extends Gateway {
    override async token() {
      return 'mock'
    }
    override async api(_: string, url: string) {
      if (url.includes('/collaborators/')) return { permission: 'write', user: { id: 9 } }
      if (url.includes('/commits/')) return { sha: latest }
      throw Error('Unrecognized local request')
    }
    override async source(i: typeof project, token: string, rev: string, path: string) {
      assert.deepEqual({ ...i }, project)
      assert.equal(token, 'mock')
      assert.equal(rev, sha)
      assert.equal(path, 'price.ts')
      return src
    }
  }
  const gh = new Mock({} as AppConfig)
  const s = '3'.repeat(64)
  db.put('session:' + s, { id: s, userId: 9, login: 'one' }, 60000)
  db.db.prepare('INSERT INTO installs VALUES(?,?,?)').run(project.id, project.installation, project.repo)
  const first = await mapRepository(db, project.id, gh, project, '', undefined, async () => ({
    sha,
    files: new Map([['price.ts', src]]),
  }))
  const version = first.updated
  const app = express()
  app.use(express.json())
  app.use(workspace(db, gh))
  app.use(((e, req, res, next) =>
    res.status(400).json({ error: e.message })) as express.ErrorRequestHandler)
  const server = app.listen(0, '127.0.0.1')
  await once(server, 'listening')
  try {
    const post = async (path: string, body: unknown, session = s) => {
      const r = await fetch(
        'http://127.0.0.1:' + (server.address() as { port: number }).port + '/' + path,
        {
          method: 'POST',
          body: JSON.stringify(body),
          headers: { 'content-type': 'application/json', cookie: 'pax=' + session },
        },
      )
      return { status: r.status, data: await r.json() }
    }
    const request = {
      mapVersion: version,
      index: 0,
      sha,
      input: { amount: 76540 },
      program: 'ignored',
      path: 'unrelated.ts',
    }
    const preview = (body: unknown) => post('map/11/try', body)
    assert.equal((await post('map/11/try', request, '0'.repeat(64))).status, 400)
    const example = await preview(request)
    assert.deepEqual(example, { status: 200, data: { input: { amount: 76540 }, value: 7654 } })
    assert.deepEqual(current(db, '11'), JSON.parse(JSON.stringify(first)))
    const save = {
      action: 'create',
      version: 0,
      reason: 'Lock this fee',
      example: 0,
      index: 0,
      sha,
      mapVersion: version,
      trial: example.data,
    }
    const send = (body: unknown) => post('projects/11', body)
    assert.equal((await send({ ...save, trial: { ...example.data, value: 100 } })).status, 400)
    assert.equal((await send({ ...save, mapVersion: 'old' })).status, 400)
    latest = 'e'.repeat(40)
    assert.equal((await send(save)).status, 400)
    assert.equal(db.load('11', '').rules.length, 0)
    latest = sha
    const pending = await send(save)
    assert.equal(pending.status, 200)
    const rule = pending.data.rules[0]
    assert.ok(rule.pending && !rule.active)
    const approve = { action: 'approve', id: rule.id, version: 1 }
    assert.equal((await send(approve)).status, 400)
    db.put('session:' + s, { id: s, userId: 9, login: 'other' }, 60000)
    const active = await send(approve)
    assert.equal(active.status, 200)
    assert.equal(health(current(db, '11'), active.data.rules[0]).status, 'Tested')
  } finally {
    server.close()
    db.db.close()
  }
})
