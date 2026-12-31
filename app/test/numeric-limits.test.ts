import assert from 'node:assert/strict'
import test from 'node:test'
import { existsSync } from 'node:fs'
import { mapFile } from '../engine/adapters/catalog.ts'
import { typescript } from '../engine/adapters/typescript.ts'
import { ask } from '../engine/catalog.ts'
import { Store } from '../server/store.ts'
import { createRule } from '../server/catalog.ts'
import { validate } from '../engine/limits.ts'
import { health } from '../engine/health.ts'
import { commitments } from '../engine/commitments.ts'
const skip = !existsSync('../target/release/parallax')
const file = (code: string) => ({ path: 'price.ts', files: { 'price.ts': code } })
const source = (expr: string) =>
  file(
    'export const high=Math.max; export const low=Math.min; export function price(floor:number,offer:number,cap:number){return ' +
      expr +
      '}',
  )
const good = source('high(floor,low(offer,cap))')
const wrong = source('low(floor,low(offer,cap))')

test(
  'an isolated integer limit binds its direction, domain and actual operation on subsequent edits',
  { skip },
  async () => {
    const items = await mapFile(good)
    const op = items.find((i) => i.name === 'price')!
    const answer = ask(items, 'Can price fall below floor?')
    assert.equal(answer.tier, 'Proven limit')
    assert.equal(answer.direction, 'lower')
    assert.equal(answer.field, 'floor')
    assert.notEqual(ask(items, 'Can price exceed floor?').tier, 'Proven limit')
    const map = {
      items,
      sha: 'one',
      updated: 'now',
      branch: 'main',
      paths: [op.path],
      scanned: [op.path],
      gaps: [],
    }
    const db = new Store(':memory:')
    const space = db.load('price', 'shop')
    const save = {
      index: items.indexOf(op),
      example: 0,
      field: 'floor',
      sha: 'one',
      reason: 'Keep the floor',
    }
    assert.throws(() => createRule(space, map, save, 'test', true))
    createRule(space, map, { ...save, direction: 'lower' }, 'test', true)
    const rule = space.rules[0]
    assert.deepEqual(rule.limit?.domains.floor, { min: 0, max: 1000 })
    assert.equal(health(map, rule).status, 'Proven')
    assert.equal(commitments(op, [rule], { field: 'floor' }).length, 0)
    assert.equal(commitments(op, [rule], { field: 'floor', direction: 'lower' }).length, 1)
    for (const head of [good, wrong]) {
      const scan = await typescript.scan({ base: good, head, watch: ['price'] })
      const c = scan.comparisons.find((c) => c.result.name === 'price')!
      const [replay] = await validate(c.after, [rule], c.runner)
      assert.equal(replay.gap, undefined)
      assert.equal(replay.failed, head === good ? 0 : 1)
      if (head === wrong) assert.ok(Number(replay.first?.actual) < Number(replay.first?.input.floor))
    }
    db.db.close()
  },
)

test('arrows and type-only overloads can prove limits for explicit arguments', { skip }, async () => {
  const arrow = file('export const cost=(floor:number,charge:number)=>Math.max(floor,charge)')
  const [x] = await mapFile(arrow)
  assert.equal(ask([x], 'Can cost be less than floor?').tier, 'Proven limit')
  const [y] = await mapFile(
    file(
      'export function fee(x:number):number; export function fee(x:number,max:number):number; export function fee(x:number,max?:number){if(max==null)return x;return Math.min(x,max)}',
    ),
  )
  assert.equal(ask([y], 'Can fee exceed max?').tier, 'Proven limit')
  assert.match(y.facts[0].proof!.scope, /supplied/)
})

test('never infer a formal limit from a mutable alias, a changed built-in or a numeric sample', async () => {
  for (const code of [
    'let upper=Math.max; export function price(a:number,b:number){return upper(a,b)}',
    'const Math={max:(a:number,b:number)=>a};export function price(a:number,b:number){return Math.max(a,b)}',
    'export function price(a:number,b:number){return a===727?b:Math.max(a,b)}',
    'export function price(a:number,b:number){return Math.max(a,b)+0.01}',
  ]) {
    const item = (await mapFile(file(code))).find((i) => i.name === 'price')!
    assert.equal(
      item.facts.find((f) => f.field === 'a' && f.direction === 'lower'),
      undefined,
      code,
    )
  }
})
