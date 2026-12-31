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

test('an advisor gets a single example and returns prose with no rule authority', async () => {
  const { httpAdvisor } = await import('../engine/advisory.ts')
  const advisor = httpAdvisor('http://localhost:11434/v1/chat/completions', 'local', async (_, opts) => {
    const request = JSON.parse(String(opts?.body))
    assert.deepEqual(JSON.parse(request.messages[1].content), {
      path: 'file.ts',
      symbol: 'price',
      example: 1,
    })
    return Response.json({ choices: [{ message: { content: 'One suggestion.' } }] })
  })
  assert.equal(
    await advisor.explain({ path: 'file.ts', symbol: 'price', example: 1 }),
    'One suggestion.',
  )
})
test('a nested callback needs a common reached input across both versions', async () => {
  const file = (op: string) => ({
    path: 'rate.ts',
    files: {
      'rate.ts': `export function rate(x:number){const apply=()=>${op === '>' ? '1' : '2'};return x${op}0?apply():0}`,
    },
  })
  const scan = await typescript.scan({ base: file('>'), head: file('<') })
  assert.equal(scan.findings.find((f) => f.symbol === 'rate.apply')?.tier, 'unchecked')
})

test('literal seeds cannot change value under the guest JSON transport', () => {
  const examples = testSeeds(
    { 'x.test.ts': 'price(-0);price(1e999);price([1e999]);price(1_000);price([2_000]);' },
    'price',
  )
  assert.deepEqual(examples, [[1000], [[2000]]])
})
