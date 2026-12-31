// All requests terminate inside this process. No key, account or live
// webhook is involved and the source fixture is synthetic.
import test from 'node:test'
import assert from 'node:assert/strict'
import express from 'express'
import { createHmac } from 'node:crypto'
import { Store } from '../server/store.ts'
import { Gateway, type AppConfig, type Installation } from '../server/github.ts'
import { workspace, webhook, syncPull } from '../server/workspace.ts'
import { presets } from '../engine/examples.ts'
import { once } from 'node:events'

test('signed event, independent review, check update and verified merge work end to end', async () => {
  const db = new Store(':memory:')
  const base = 'a'.repeat(40),
    head = 'b'.repeat(40),
    merge = 'd'.repeat(40)
  const source = presets['Shipping fees']
  const config = {
    appId: '8',
    origin: 'https://example.invalid',
    slug: 'sample',
    webhook: 'local-test',
  } as AppConfig
  const installation: Installation = { repo: 'test/shop', id: '15', installation: 7 }
  let phase = 'open',
    actor = 'owner'
  const sent: any[] = []
  class TestGateway extends Gateway {
    override async token() {
      return 'local'
    }
    override async api(_: string, url: string, method = 'GET', data?: any) {
      if (url.includes('/collaborators/')) return { permission: 'write', user: { id: 9 } }
      if (url.includes('/files?')) return [{ filename: 'shipping.ts', status: 'modified' }]
      if (url.endsWith('/pulls/13'))
        return {
          base: { sha: base },
          head: { sha: head },
          state: phase,
          number: 13,
          user: { login: actor },
          title: 'Pricing',
          changed_files: 1,
          merged: phase === 'closed',
          merge_commit_sha: merge,
        }
      if (url.includes('/contents/')) {
        const path = url.split('contents/')[1].split('?')[0]
        const value =
          path === 'shipping.ts'
            ? url.endsWith(base)
              ? source.before
              : source.after
            : JSON.stringify({ version: 1, operations: [{ path: 'shipping.ts', ...source.options }] })
        return {
          type: 'file',
          path,
          encoding: 'base64',
          size: value.length,
          content: Buffer.from(value).toString('base64'),
        }
      }
      if (url.includes('/check-runs?'))
        return {
          check_runs: sent.length
            ? [{ external_id: sent[0].data.external_id, app: { id: 8 }, id: 500 }]
            : [],
        }
      if (url.includes('/check-runs')) {
        sent.push({ method, data })
        return {}
      }
      throw Error('Unexpected test URL ' + url)
    }
  }
  const gh = new TestGateway(config)
  const app = express()
  app.use(webhook(db, gh))
  app.use(express.json())
  app.use(workspace(db, gh))
  app.use(((e, req, res, next) =>
    res.status(400).json({ error: e.message })) as express.ErrorRequestHandler)
  const server = app.listen(0, '127.0.0.1')
  await once(server, 'listening')
  const endpoint = 'http://127.0.0.1:' + (server.address() as { port: number }).port
  try {
    const payload = JSON.stringify({
      action: 'opened',
      number: 13,
      repository: { id: 15, full_name: 'test/shop' },
      installation: { id: 7 },
    })
    const send = (auth: string) =>
      fetch(endpoint + '/webhook', {
        method: 'POST',
        headers: {
          'content-type': 'application/json',
          'x-github-event': 'pull_request',
          'x-github-delivery': 'test-event',
          'x-hub-signature-256': auth,
        },
        body: payload,
      })
    assert.equal((await send('bad')).status, 401)
    const sig = 'sha256=' + createHmac('sha256', config.webhook).update(payload).digest('hex')
    assert.equal((await send(sig)).status, 202)
    await send(sig)
    assert.equal(db.db.prepare('SELECT * FROM jobs').all().length, 1)
    await syncPull(db, gh, { ...installation, number: 13 })
    assert.equal(sent[0].method, 'POST')
    assert.equal(sent[0].data.conclusion, 'action_required')
    const id = 'a'.repeat(64)
    db.put('session:' + id, { id, userId: 9, login: 'owner' }, 10000)
    const vote = (index: number, version: number) =>
      fetch(endpoint + '/projects/15', {
        method: 'POST',
        headers: { 'content-type': 'application/json', cookie: 'pax=' + id },
        body: JSON.stringify({
          action: 'decide',
          version,
          number: 13,
          head,
          file: 0,
          index,
          decision: 'Intended',
          reason: 'Approved test',
        }),
      })
    assert.equal((await vote(0, 1)).status, 400)
    actor = 'someone-else'
    db.put('session:' + id, { id, userId: 9, login: 'independent' }, 60000)
    assert.equal((await vote(0, 1)).status, 200)
    assert.equal((await vote(1, 1)).status, 400)
    assert.equal((await vote(1, 2)).status, 200)
    assert.equal(sent.at(-1).method, 'PATCH')
    assert.equal(sent.at(-1).data.conclusion, 'success')
    phase = 'closed'
    await syncPull(db, gh, { ...installation, number: 13 })
    assert.equal(db.load('15', '').rules.filter((r) => r.active).length, 2)
  } finally {
    server.close()
    db.db.close()
  }
})
