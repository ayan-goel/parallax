import assert from 'node:assert/strict'
import test from 'node:test'
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { assess, score } from './score.mjs'

const load = (name) => readFileSync(new URL(name, import.meta.url), 'utf8')
const pairs = JSON.parse(load('pairs.json'))
test('fixed denominator and the exact order committed before opening source', () => {
  const ranks = load('pool.txt').trim().split('\n')
  assert.equal(ranks.length, 576)
  assert.deepEqual(ranks, [...ranks].sort())
  assert.equal(new Set(pairs.map((x) => x.repo.toLowerCase().split('/')[0])).size, 12)
  for (const row of pairs) {
    const key = 'parallax-caller-1|' + row.repo.toLowerCase() + '#' + row.pr
    assert.equal(ranks[row.rank - 1], createHash('sha256').update(key).digest('hex'))
    assert.match(row.base, /^[0-9a-f]{40}$/)
    assert.match(row.head, /^[0-9a-f]{40}$/)
  }
})
test('a test pass, a missing result, a helper or a changed scenario cannot stand in for a replay', () => {
  const observation = { input: 'x', outer: 'op', observed: '0', traced: '0', reached: true }
  const side = [observation, observation]
  const evidence = { base: side, head: side, reviewed: true }
  assert.equal(assess(evidence), true)
  for (const patch of [
    { input: 'y' },
    { outer: 'helper' },
    { reached: false },
    { observed: null },
    { traced: '1' },
  ])
    assert.equal(assess({ ...evidence, head: [observation, { ...observation, ...patch }] }), false)
  for (const patch of [
    { base: [] },
    { head: [observation] },
    { reviewed: false },
    { passedTests: 100, head: null },
  ])
    assert.equal(assess({ ...evidence, ...patch }), false)
})
test('all three thresholds must hold, with zero credit for absent slots', () => {
  assert.equal(score(5, 4, 8, 3).pass, true)
  for (const counts of [
    [0, 0, 7, 3],
    [4, 6, 8, 3],
    [2, 3, 8, 2],
  ])
    assert.equal(score(...counts).pass, false)
})
