import test from 'node:test'
import assert from 'node:assert/strict'
import { typescript } from '../engine/adapters/typescript.ts'
import { testSeeds } from '../engine/adapters/mining.ts'
import { publicLink } from '../server/public.ts'
import { run } from '../server/run.ts'
import { presets } from '../engine/examples.ts'
import { existsSync } from 'node:fs'

test('no alternate host or redirects in the public link parser', () => {
  assert.deepEqual(publicLink('https://github.com/example/site/pull/45/files'), {
    repo: 'example/site',
    number: 45,
  })
  for (const url of [
    'https://example.com/test/site/pull/2',
    'https://github.com/not/a/pull/3/extra',
    'file:///tmp/code',
    'https://github.com/../thing/pull/3',
  ])
    assert.throws(() => publicLink(url))
})
test('probe must reach both original operations and reproduce the observed outcome', async () => {
  const source = (n: number) => ({
    path: 'test.ts',
    files: { 'test.ts': 'export function add(opts:{n:number}){return opts.n+' + n + '}' },
  })
  const base = source(1),
    head = source(2)
  const fixture = {
    title: 'test',
    symbol: 'add',
    inputs: [{ n: 3 }],
    probe: 'function observe(n){return add({n})}',
  }
  const result = await typescript.scan({ base, head, scenarios: [fixture] })
  assert.equal(result.findings[0].tier, 'tested')
  assert.equal(result.comparisons[0].result.changes[0].rows[0].after, 5)
  const bad = await typescript.scan({
    base,
    head,
    scenarios: [{ ...fixture, probe: 'function observe(n){return n}' }],
  })
  assert.equal(bad.findings[0].tier, 'unchecked')
})
test('test mining uses constants and never imports the tests', () => {
  assert.deepEqual(testSeeds({ 'x.test.ts': 'call(1, [], async x=>x); throw Error("No");' }, 'call'), [
    [1, []],
  ])
})
test('server worker uses Rust replay for provable comparisons when present', async () => {
  const result = await run(presets['Equivalent rewrite'])
  if (existsSync('../target/release/parallax')) assert.equal(result.proof?.queries, 2)
})
