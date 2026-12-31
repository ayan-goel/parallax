// Independent numerical checks happen after execution. These values and
// functions are never provided to the guest. A semantic review is still
// needed for the question, units, scope and interpretation of the result.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
const rows = JSON.parse(readFileSync(process.argv[2], 'utf8'))
const entered = rows.filter((c) => c.label === 'Tested')
assert.deepEqual(
  entered.map((c) => c.id),
  [1, 2, 5, 5, 6, 8],
)
assert.deepEqual(
  rows.filter((c) => c.label !== 'Tested').map((c) => c.id),
  [3, 4, 7, 9, 10],
)
for (const r of rows) assert.ok(!r.error && r.checks.includes('body knockout'))
const all = entered.map((c) => c.rows.map((r) => r.observation))
const [php, india, annuity, linear, emi, manager] = all
// Employed monthly BIR at 50,000. Annual basic pay 600,000, graduated
// charge through 400,000 plus 20% of the remainder. No other deductions.
assert.ok(Math.abs(php[0] * 12 - 62500) < 1e-7)
assert.equal(php[1], 0)
assert.ok(Math.abs(php[2] * 12 - 86500) < 1e-7)
// Salary 50,000 alone falls below both regimes' initial slabs. The
// higher-income test reproduces the project's published new-regime test.
assert.deepEqual(india.slice(0, 3), [0, 0, 208000])
assert.equal(india[3], 413400)
// Instead of the annuity formula, solve by bisecting the payment needed to
// pay down the debt over the requested number of monthly balances.
function payment(principal, percent, years) {
  let low = 0,
    high = principal
  for (let k = 0; k < 70; k++) {
    const guess = (low + high) / 2
    let debt = principal
    for (let month = 0; month < years * 12; month++) debt += (debt * percent) / 1200 - guess
    if (debt > 0) low = guess
    else high = guess
  }
  return (low + high) / 2
}
assert.deepEqual(
  annuity,
  [200000, 180000].map((p) => Math.round(payment(p, 5, 30))),
)
assert.deepEqual(
  linear,
  [200000, 180000].map((p) => Math.round(p / 360 + (p * 0.05) / 12)),
)
assert.deepEqual(
  emi,
  [
    [100000, 5],
    [200000, 5],
    [100000, 4],
  ].map(([p, n]) => Math.round(payment(p, 8, n))),
)
assert.deepEqual(
  manager.map((c) => c.record),
  [
    { status: 202, decision: 'APPROVED', dispatch: 'APPROVED' },
    { status: 403, dispatch: 'none' },
    { status: 403, dispatch: 'none' },
  ],
)
assert.equal(rows.find((c) => c.id === 7).rows[0].observation.at(-1), 140000)
console.log('Five scoped results matched the checks. Five cases remain unanswered.')
