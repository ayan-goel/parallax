import assert from 'node:assert/strict'
import test from 'node:test'
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { assess, score } from './score.mjs'

const load = (file) => JSON.parse(readFileSync(new URL(file, import.meta.url)))
const pairs = load('pairs.json')
const { rows } = load('results.json')

test('all frozen slots and arms are present, within budget and charged once', () => {
  assert.deepEqual(
    rows.map((row) => row.id),
    pairs.map((pair) => pair.id),
  )
  for (const [i, row] of rows.entries()) {
    for (const arm of ['A', 'B', 'matched', 'C']) {
      assert(row[arm].wall >= 0 && row[arm].wall <= 900)
      assert(row[arm].cpu >= 0)
    }
    for (const arm of ['A', 'B', 'matched']) {
      assert.equal(row[arm].stable, true)
      assert.equal(row[arm].questionAnswers, 0)
      assert.equal(row.strict[arm], false)
    }
    assert.equal(assess(row.evidence), row.strict.C)
    if (!row.strict.C) {
      assert(row.gap && !row.gap.includes('Pending'))
      continue
    }
    for (const side of ['base', 'head']) {
      // A successful assertion within a failed worker remains diagnostic only.
      assert.deepEqual(row.C.results[side].slice(1, 4), ['completed', 'completed', 'completed'])
      assert.equal(
        row.evidence[side][0].input,
        createHash('sha256').update(pairs[i].question).digest('hex'),
      )
      assert(row.C.traceFiles[side === 'base' ? 0 : 1] > 0)
    }
  }
})

test('the declared automatic gate excludes assisted and matched runs', () => {
  const n = (arm) => rows.filter((row) => row.strict[arm]).length
  const applications = rows.filter(
    (row, i) => row.strict.C && pairs[i].stratum === 'application',
  ).length
  const verdict = score(n('A'), n('B'), n('C'), applications)
  assert.deepEqual(verdict, { a: 0, b: 0, c: 2, applications: 1, gain: 2, pass: false })
  assert.equal(rows.filter((row) => row.assisted?.confirmed).length, 3)
  assert.equal(rows.filter((row) => row.strict.C || row.assisted?.confirmed).length, 5)
  console.log(JSON.stringify(verdict))
})

test('archive and source targets cover the same pinned projects', () => {
  const archive = load('archive-inventory.json')
  const targets = load('targets.json')
  assert.deepEqual(
    archive.map((x) => x.id),
    pairs.flatMap((p) => [p.id + '-base', p.id + '-head']),
  )
  for (const item of archive) {
    assert(item.files > 0)
    assert.match(item.sha256, /^[a-f0-9]{64}$/)
  }
  assert.deepEqual(
    Object.keys(targets),
    pairs.map((p) => p.id),
  )
  for (const [i, row] of rows.entries()) {
    for (const [index, side] of ['base', 'head'].entries()) {
      assert(row.C.filesProvided[index] <= archive[i * 2 + index].files)
      assert(targets[row.id].paths[side].length <= row.matched.targetFiles[index])
    }
  }
})
