import test from 'node:test'
import assert from 'node:assert/strict'
import { mapFile } from '../engine/adapters/catalog.ts'
import { snapshot } from '../server/snapshot.ts'
import { typescript } from '../engine/adapters/typescript.ts'
import { enforce } from '../engine/enforce.ts'
import { mapRepository, createRule } from '../server/catalog.ts'
import { Store } from '../server/store.ts'
import type { Gateway } from '../server/github.ts'
const path = 'src/lib/calc.ts'
const files: Record<string, string> = {
  'src/data/prices.ts': "export const prices={CA:4,TX:6};export type State='CA'|'TX'",
  'tsconfig.json': JSON.stringify({ compilerOptions: { paths: { '@/*': ['./src/*'] } } }),
  [path]:
    "import {prices,type State} from '@/data/prices'; export function stateTax(income:number,state:State){return income*prices[state]/100}",
}
function load(data = files) {
  return snapshot(path, async (k) => {
    if (!Object.hasOwn(data, k)) throw Error()
    return data[k]
  })
}
test('resolve explicit local aliases and state choices at the pinned commit and catch changed data', async () => {
  const base = await load()
  const item = (await mapFile(base))[0]
  assert.equal(item.name, 'stateTax')
  assert.deepEqual(item.editable?.state, ['CA', 'TX'])
  assert.ok(item.examples.some((e) => e.input.state === 'TX' && e.input.income === 100 && e.value === 6))
  const db = new Store(':memory:')
  const project = { id: '1', repo: 'example/tax', installation: 0 }
  const other = Array.from(
    { length: 9 },
    (_, i) => ['src/ui/' + i + '.ts', 'export function ui(v: number){return v}'] as [string, string],
  )
  const m = await mapRepository(db, '1', {} as Gateway, project, '', undefined, async () => ({
    sha: 'f'.repeat(40),
    files: new Map([...other, ...Object.entries(files)]),
  }))
  const i = m.items.findIndex((x) => x.name === 'stateTax')
  assert.ok(i >= 0)
  const s = db.load('1', project.repo)
  createRule(
    s,
    m,
    {
      index: i,
      example: m.items[i].examples.findIndex((e) => e.input.state === 'TX' && e.input.income === 100),
      sha: m.sha,
      reason: 'The example rate applies',
    },
    'Owner',
    true,
  )
  const head = await load({
    ...files,
    'src/data/prices.ts': files['src/data/prices.ts'].replace('TX:6', 'TX:9'),
  })
  const check = await typescript.scan({ base, head, watch: [item.name] })
  assert.equal(enforce('', s.rules, check.comparisons[0].runner)[0].failed, 1)
  db.db.close()
})
test('a bare alias is never guessed, and no config is executed or read from the host', async () => {
  for (const config of [
    {},
    { extends: './other', compilerOptions: { paths: { '@/*': ['src/*'] } } },
    { compilerOptions: { paths: { '@/*': ['../src/*'] } } },
    { compilerOptions: { paths: { '@/*': ['src/*', 'alt/*'] } } },
  ]) {
    const input = await load({ ...files, 'tsconfig.json': JSON.stringify(config) })
    assert.ok((await mapFile(input))[0].gap)
  }
})
