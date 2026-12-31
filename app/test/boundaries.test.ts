import test from 'node:test'
import assert from 'node:assert/strict'
import { typescript } from '../engine/adapters/typescript.ts'
import { mapFile } from '../engine/adapters/catalog.ts'

test('imported records and one-type intersections use only the two linked snapshots', async () => {
  const revision = (n: number) => ({
    path: 'src/view.ts',
    files: {
      'src/view.ts': `import type {Quote} from './types'; export const cost=(input:Quote)=>({price:input.amount*${n},count:input.quantity})`,
      'src/types.ts':
        'type Base={amount:number};type Line<T>=T & {quantity:number};export type Quote=Line<Base>',
    },
  })
  const base = revision(1),
    head = revision(2)
  const scan = await typescript.scan({ base, head })
  assert.equal(scan.findings[0].tier, 'tested', scan.findings[0].reason)
  assert.ok(scan.comparisons[0].result.changed > 0)
  assert.ok(scan.comparisons[0].runner?.fixture)
  const path = 'src/view.ts'
  const noTypes = await typescript.scan({ base: { path, files: { [path]: base.files[path] } }, head })
  assert.equal(noTypes.findings[0].tier, 'unchecked')
})
test('a public price change near a half step is visible with default arguments', async () => {
  const revision = (adjust: string) => ({
    path: 'src/round.ts',
    files: {
      'src/round.ts': `export function adjust(value:number,places=0){return Math.round((value${adjust})*10**places)}`,
    },
  })
  const scan = await typescript.scan({ base: revision(''), head: revision('+0.00000000001') })
  const changed = scan.comparisons[0].result.changes.flatMap((c) => c.rows)
  assert.ok(
    changed.some(
      (r) =>
        r.input.places === 0 && r.input.value === 0.49999999999999994 && r.before === 0 && r.after === 1,
    ),
  )
})
test('call an unnamed default export by its actual binding, with a useful stable name', async () => {
  const file = (c: string) => ({
    path: 'util/above.ts',
    files: { 'util/above.ts': 'export default (x:number)=>x' + c + '4' },
  })
  const [item] = await mapFile(file('>='))
  assert.equal(item.name, 'above')
  assert.ok(item.count)
  const scan = await typescript.scan({ base: file('>'), head: file('>=') })
  assert.equal(scan.comparisons[0].result.changes[0].rows[0].input.x, 4)
})

test('preserve integer precision past Number and never bind a saved bigint to an ordinary argument', async () => {
  const { enforce } = await import('../engine/enforce.ts')
  const revision = (suffix: string) => ({
    path: 'price.ts',
    files: { 'price.ts': 'export function due(x:bigint){return x' + suffix + '}' },
  })
  const base = revision(''),
    head = revision('+1n')
  const result = await typescript.scan({ base, head })
  const entry = result.comparisons[0]
  assert.ok(entry)
  assert.equal(entry.result.proof, undefined)
  const row = entry.result.changes
    .flatMap((c) => c.rows)
    .find((r) => JSON.stringify(r.input.x) === '{"bigint":"9007199254740993"}')
  assert.ok(row)
  assert.deepEqual(row.after, { bigint: '9007199254740994' })
  const rule = {
    active: true,
    id: 'cents',
    operation: 'due',
    points: [{ input: row.input, expected: row.after }],
  } as import('../engine/rules.ts').Rule
  assert.equal(enforce(entry.after, [rule], entry.runner)[0].failed, 0)
  assert.ok(enforce(entry.after, [rule], { ...entry.runner!, bigints: [] })[0].gap)
})

test('a saved unnamed default export cannot silently follow another operation', async () => {
  const { enforce } = await import('../engine/enforce.ts')
  const base = { path: 'a.ts', files: { 'a.ts': 'export default (x:number)=>x+1' } }
  const head = { path: 'a.ts', files: { 'a.ts': 'export default (x:number)=>x+2' } }
  const [entry] = (await typescript.scan({ base, head })).comparisons
  const rule = {
    active: true,
    id: 'ok',
    path: 'a.ts',
    reason: 'Keep the default function',
    scope: '2',
    unit: 'plain',
    source: 'test',
    owner: 'test',
    created: '2026-12-30T00:00:00Z',
    decision: 'Intended',
    operation: 'a',
    defaultExport: true,
    points: [{ input: { x: 2 }, expected: 4 }],
  } as import('../engine/rules.ts').Rule
  assert.equal(enforce(entry.after, [rule], entry.runner)[0].failed, 0)
  assert.ok(enforce('export function a(x:number){return x+2}', [rule])[0].gap)
})
