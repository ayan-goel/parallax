import test from 'node:test'
import assert from 'node:assert/strict'
import { analyze } from '../engine/analyze.ts'
import { presets } from '../engine/examples.ts'
const sample = presets['Shipping fees']
test('all assignments accounted for, with the boundary separate', () => {
  const report = analyze(sample.before, sample.after, sample.options)
  assert.equal(report.checked, 402)
  assert.equal(report.changed, 302)
  assert.equal(report.exhaustive, true)
  assert.equal(report.changes.length, 2)
  const rows = report.changes.flatMap((c) => c.rows)
  assert.equal(new Set(rows.map((r) => JSON.stringify(r.input))).size, 302)
  assert.equal(rows.filter((r) => r.after === 0).length, 1)
  for (const { input, before, after } of rows) {
    assert.equal(before, input.member && +input.subtotal > 100 ? 0 : 8)
    assert.equal(after, input.member && +input.subtotal >= 100 ? 0 : 6)
  }
})
test('domains are explicit and cannot silently stretch a finite claim', () => {
  const { before, after, options } = presets['Equivalent rewrite']
  const same = analyze(before, after, options)
  assert.equal(same.checked, 10201)
  assert.equal(same.changed, 0)
  assert.equal(analyze(before, after).exhaustive, false)
  assert.throws(() => analyze(before, after, { domains: { balance: { min: 1, max: 0 } } }))
})
test('no execution of imports, loops, hidden globals or arbitrary effects', () => {
  for (const code of [
    'process.exit()',
    'globalThis.x',
    'console.log(n)',
    'eval("1")',
    'Math.random()',
    'n.valueOf()',
    'n=2',
  ]) {
    const fn = 'function sample(n:number) {return ' + code + '}'
    assert.throws(() => analyze(fn, fn))
  }
})
test('distinct thrown errors, arrays, and value rejection are explicit', () => {
  const fn = 'export function quote(x:number, digits=0){return Math.round(x)}'
  const guarded = fn.replace(
    'return',
    'if (!Number.isInteger(digits)) throw new Error("Invalid");return',
  )
  const { changes } = analyze(fn, guarded, {
    domains: { x: { values: [1.25] }, digits: { values: [1, 1.1] } },
  })
  assert.deepEqual(changes[0].rows[0].after, { threw: 'Invalid' })
  const sum = 'function sum(xs: readonly number[]){let n=0; for(const x of xs){n+=x} return n}'
  assert.equal(analyze(sum, sum).changed, 0)
  assert.throws(() => analyze('function f(x:number){return x/0}', 'function f(x:number){return x}'))
})
