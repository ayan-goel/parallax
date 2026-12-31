import assert from 'node:assert/strict'
import { generate } from './probe.mjs'
const original = 'const p = 1; expect(total(p)).toBe(999); assert.strictEqual(gross(2), 887);'
const records = generate(original, 'test.js', 'What is the price?', false)
assert(!records.includes('999') && !records.includes('887'))
assert(records.includes('total(p)') && records.includes('gross(2)'))
const t = 'const s = { annualSalaryPence: 8775000, age: 45 }; expect(calc(s)).toBe(2);'
assert(generate(t, 'test.ts', 'For a salary of 60 GBP?', true).includes('annualSalaryPence: 6000'))
assert(generate(t, 'test.ts', 'For a salary of 60 GBP?', true).includes('age: 45'))
const c =
  'const x={ lines:[{price:"12.55",taxRate:10},{price:"14.50"}] }; expect(run(x)).toEqual(output)'
const p = generate(c, 'test.ts', 'For a one-line 12.55 USD invoice?', true)
assert(p.includes('12.55') && !p.includes('14.50') && !p.includes('taxRate'))
console.log('Assertion isolation and input binding checks passed')
