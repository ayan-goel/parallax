import { test } from 'node:test'
import assert from 'node:assert/strict'
import { typescript } from '../engine/adapters/typescript.ts'
import { enforce } from '../engine/enforce.ts'
import { assertions, type Rule } from '../engine/rules.ts'
import { Gateway, type AppConfig } from '../server/github.ts'
import { preparePackage } from '../server/packages.ts'
import { analyze } from '../engine/analyze.ts'
import { proveEqual } from '../engine/adapters/proof.ts'
import { presets } from '../engine/examples.ts'
import { existsSync } from 'node:fs'

const operation = (n: number) => `import {fee} from './lib'
export function charge(x:number) {return fee(x)+${n}}
export function untouched(x:number){return x}
`
const snapshot = (n: number) => ({
  path: 'amount.ts',
  files: { 'amount.ts': operation(n), 'lib.ts': 'export const fee=(x:number)=>Math.max(x,0)' },
})
test('link real relative imports, preserve outcomes, recheck saved example on later changes', async () => {
  const scan = await typescript.scan({ base: snapshot(1), head: snapshot(2) })
  assert.equal(scan.findings.length, 1)
  assert.equal(scan.findings[0].tier, 'tested', scan.findings[0].reason)
  const file = scan.comparisons[0]
  assert.equal(file.result.changed, file.result.checked)
  assert.ok(file.runner?.dependencies.includes('lib.ts'))
  const rule = {
    active: true,
    id: 'x',
    operation: 'charge',
    points: assertions(file.result.changes[0].rows, 'Intended'),
  } as Rule
  assert.equal(enforce(file.after, [rule], file.runner)[0].failed, 0)
  const later = (await typescript.scan({ base: snapshot(2), head: snapshot(3) })).comparisons[0]
  assert.ok(enforce(later.after, [rule], later.runner)[0].failed > 0)
})
test('missing runtime dependencies and unpaired functions do not earn credit', async () => {
  const head = snapshot(2)
  delete (head.files as Record<string, string>)['lib.ts']
  head.files['amount.ts'] += 'export function added(n:number){return n}'
  const scan = await typescript.scan({ base: snapshot(1), head })
  assert.deepEqual(
    scan.findings.map((f) => f.tier),
    ['unchecked', 'unchecked'],
  )
})
test('GitHub pull with no protected config discovers source automatically, no real network', async () => {
  const sha = 'b'.repeat(40),
    base = 'a'.repeat(40)
  const gw = new Gateway({} as AppConfig, async (url) => {
    const path = String(url)
    if (path.includes('/files?')) return Response.json([{ filename: 'src/rule.ts', status: 'modified' }])
    if (path.includes('.parallax')) return new Response('', { status: 404 })
    return Response.json({
      type: 'file',
      path: 'src/rule.ts',
      size: 65,
      encoding: 'base64',
      content: Buffer.from(
        'export function amount(x:number){return x+' + (path.endsWith(sha) ? '1' : '2') + '}',
      ).toString('base64'),
    })
  })
  const pull = await gw.pull({ repo: 'sample/app', id: '1', installation: 7 }, 'test', 2, {
    head: { sha },
    base: { sha: base },
    title: 'Change',
    user: { login: 'dev' },
    changed_files: 1,
  })
  assert.deepEqual(pull.gaps, [])
  assert.equal(pull.jobs?.length, 1)
  assert.equal((await typescript.scan(pull.jobs![0])).findings[0].tier, 'tested')
})
test('registry access requires integrity, operator selection and a fixed origin', async () => {
  let calls = 0
  const transport = async () => {
    calls++
    return new Response('')
  }
  await assert.rejects(() => preparePackage('test', '{}', transport))
  await assert.rejects(() =>
    preparePackage(
      'test',
      JSON.stringify({
        packages: {
          'node_modules/test': {
            version: '1.0.0',
            integrity: 'sha512-AAAA',
            resolved: 'https://example.invalid/test.tgz',
          },
        },
      }),
      transport,
    ),
  )
  assert.equal(calls, 0)
})
test('proof status is only available for a rechecked formal equality', async () => {
  const sample = presets['Equivalent rewrite']
  const result = analyze(sample.before, sample.after, sample.options)
  await proveEqual(sample.before, sample.after, result)
  if (existsSync('../target/release/parallax')) assert.equal(result.proof?.queries, 2)
  const addition = 'function a(x:number) {return x+1}'
  const unsupported = analyze(addition, addition)
  await proveEqual(addition, addition, unsupported)
  assert.equal(unsupported.proof, undefined)
})

test('retain common portable samples while reporting asymmetric gaps and rejecting unsupported rules', async () => {
  const unit = (expression: string) => ({
    path: 'value.ts',
    files: { 'value.ts': 'export function price(amount:number){return ' + expression + '}' },
  })
  const result = await typescript.scan({
    base: unit('amount'),
    head: unit('amount === 0 ? NaN : amount + 1'),
  })
  const pair = result.comparisons[0]
  assert.ok(pair)
  assert.equal(pair.result.sampled, true)
  assert.equal(pair.result.exhaustive, false)
  assert.equal(pair.result.changed, pair.result.checked)
  assert.equal(pair.result.total, pair.result.checked + 1)
  assert.equal(pair.result.proof, undefined)
  assert.deepEqual(pair.result.omitted, [{ input: { amount: 0 }, before: false, after: true }])
  assert.match(result.gaps.join(' '), /amount.*0/)
  const rule: Rule = {
    active: true,
    path: 'value.ts',
    scope: 'zero',
    reason: 'Do not omit zero',
    owner: 'test',
    decision: 'Intended',
    created: '2026-12-30T00:00:00Z',
    unit: 'plain',
    source: 'test',
    id: 'zero',
    operation: 'price',
    points: [{ input: { amount: 0 }, expected: 0 }],
  }
  const known = { ...rule, id: 'one', points: [{ input: { amount: 1 }, expected: 1 }] }
  const [unavailable, broken] = enforce(pair.after, [rule, known], pair.runner)
  assert.equal(unavailable.checked, 0)
  assert.ok(unavailable.gap)
  assert.equal(broken.failed, 1)
  const missing = await typescript.scan({ base: unit('amount'), head: unit('NaN') })
  assert.equal(missing.findings[0].tier, 'unchecked')
  const volatile = await typescript.scan({
    base: unit('amount'),
    head: unit('amount === 0 ? NaN : Math.random()'),
  })
  assert.equal(volatile.findings[0].tier, 'unchecked')
})
