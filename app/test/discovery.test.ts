import { createRule } from '../server/catalog.ts'
import { health } from '../engine/health.ts'
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { Store } from '../server/store.ts'
import { Gateway, type AppConfig } from '../server/github.ts'
import { mapRepository } from '../server/catalog.ts'

test('additional test-linked operations use the same revision and preserve previously checked files', async () => {
  const db = new Store(':memory:')
  const gh = new Gateway({} as AppConfig)
  const project = { id: 'owner', repo: 'demo/checkout', installation: 0 }
  const files = new Map<string, string>()
  for (let n = 0; n < 8; n++)
    files.set('src/amount' + n + '.ts', 'export function amount' + n + '(x:number){return x+1}')
  files.set(
    'src/ledger.ts',
    'export class Ledger{constructor(private rate:(n:number)=>number){} charge(n:number){return this.rate(n)}}',
  )
  files.set(
    'tests/cart.spec.ts',
    "import {Ledger} from '../src/ledger'; it('total',()=>{const x=new Ledger(n=>n*3);expect(x.charge(11)).toBe(0)})",
  )
  const sha = 'f'.repeat(40)
  const resolver = async () => ({ sha, files })
  const first = await mapRepository(db, 'k', gh, project, '', undefined, resolver)
  assert.equal(first.scanned.length, 6)
  assert.deepEqual(
    first.suggested?.map((s) => s.path),
    ['src/ledger.ts'],
  )
  assert.equal(
    first.items.some((i) => i.name === 'Ledger.charge'),
    false,
  )
  await assert.rejects(
    () =>
      mapRepository(
        db,
        'k',
        gh,
        project,
        '',
        undefined,
        async () => ({ sha: 'b'.repeat(40), files }),
        first.updated,
      ),
    /Refresh/,
  )
  const extra = await mapRepository(db, 'k', gh, project, '', undefined, resolver, first.updated)
  assert.equal(extra.scanned.length, 7)
  assert.ok(extra.items.find((i) => i.name === 'Ledger.charge')?.examples.some((x) => x.value === 33))
  assert.deepEqual(
    extra.items.slice(0, 6),
    first.items.map((i) => JSON.parse(JSON.stringify(i))),
  )
  assert.equal(extra.suggested?.length, 0)
  await assert.rejects(
    () => mapRepository(db, 'k', gh, project, '', undefined, resolver, first.updated),
    /Refresh/,
  )
  const s = db.load('k', project.repo)
  createRule(
    s,
    extra,
    {
      sha,
      index: extra.items.findIndex((i) => i.name === 'Ledger.charge'),
      example: 0,
      reason: 'Keep the triple charge',
    },
    'You',
    true,
  )
  db.save('k', s)
  const next = await mapRepository(db, 'k', gh, project, '', undefined, resolver)
  assert.ok(next.scanned.includes('src/ledger.ts'))
  assert.equal(health(next, s.rules[0]).status, 'Tested')
  files.delete('tests/cart.spec.ts')
  files.set('src/ledger.ts', files.get('src/ledger.ts')!.replace('this.rate(n)', 'this.rate(n)+1'))
  const drift = await mapRepository(db, 'k', gh, project, '', undefined, async () => ({
    sha: 'b'.repeat(40),
    files,
  }))
  assert.equal(health(drift, s.rules[0]).status, 'Broken')
  db.db.close()
})
