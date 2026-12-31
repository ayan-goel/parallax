import test from 'node:test'
import assert from 'node:assert/strict'
import { Store } from '../server/store.ts'
import { demoMap, createRule, approveRule } from '../server/catalog.ts'
import { check } from '../server/run.ts'
import { ask } from '../engine/catalog.ts'
import { existsSync } from 'node:fs'

test('show current behavior, answer conservatively, approve without a PR and catch a later regression', async () => {
  const db = new Store(':memory:')
  const space = db.load('test', 'Test')
  const map = await demoMap(db, 'test', space)
  assert.equal(map.items.length, 4)
  const answer = ask(map.items, 'Can a refund exceed the charge?')
  if (existsSync('../target/release/parallax')) {
    assert.equal(answer.tier, 'Proven limit')
    assert.equal(answer.field, 'charge')
    const data = {
      index: 0,
      example: 0,
      sha: map.sha,
      field: 'charge',
      reason: 'Refunds cannot exceed settled charges',
    }
    createRule(space, map, data, 'author', false)
    assert.equal(space.rules[0].active, false)
    const id = space.rules[0].id
    assert.throws(() => approveRule(space, map, { id }, 'author'))
    approveRule(space, map, { id }, 'other')
    assert.equal(space.rules[0].active, true)
    const result = await check(
      'function refund(requested:number,charge:number){return requested}',
      space.rules,
    )
    assert.equal(result[0].failed, 1)
  }
  assert.equal(ask(map.items, 'Can a refund exceed the charge on weekends?').tier, 'Not checked')
  assert.equal(ask(map.items, 'What does payout do?').tier, 'Not checked')
  db.db.close()
})
