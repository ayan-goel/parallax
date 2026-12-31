// Run only in the read-only, network-disabled application image. The guest
// receives a source bundle, never host I/O, environment variables or a VM API.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { compileOperation, replayModule } from '/srv/engine/adapters/module.ts'
import { inventory } from '/srv/engine/adapters/typescript.ts'
import { plans } from './plans.mjs'
const read = (name) => JSON.parse(readFileSync(name, 'utf8'))
const expected = read(new URL('files.json', import.meta.url))
const pins = read(new URL('revisions.json', import.meta.url))
const digest = (text) => createHash('sha256').update(text).digest('hex')

function replaceBody(text, [start, end, block], expr) {
  const body = block ? '{return ' + expr + '}' : '(' + expr + ')'
  return text.slice(0, start) + body + text.slice(end)
}
function checkSource(id) {
  const sources = read('/inputs/' + id + '.json')
  assert.deepEqual(Object.keys(sources).sort(), Object.keys(expected[id - 1]).sort())
  for (const [name, raw] of Object.entries(sources)) assert.equal(digest(raw), expected[id - 1][name])
  return sources
}
function bind(plan, raw) {
  let name = plan.symbol,
    code = raw[plan.path]
  const original = inventory(plan.path, code).get(name)
  assert.ok(original, 'No original target ' + name)
  if (plan.method || plan.local) {
    // A hand-built receiver may supply inputs, but the original method is
    // copied intact by its syntax span. No arithmetic or condition is edited.
    assert.ok(code.includes(original.source))
    code = plan.local ? original.source : 'class ' + plan.method + '{\n' + original.source + '\n}'
    if (plan.local) name = name.split('.').at(-1)
  }
  const bound = inventory(plan.path, code).get(name)
  assert.ok(bound, 'Missing binding ' + name)
  const [a, b] = original.body,
    [c, d] = bound.body
  assert.equal(raw[plan.path].slice(a, b), code.slice(c, d))
  const files = Object.fromEntries((plan.sources ?? []).map((k) => [k, raw[k]]))
  assert.ok(!Object.hasOwn(files, plan.path))
  files[plan.path] = code
  if (plan.bridge) {
    assert.ok(!Object.hasOwn(files, 'src/libs/index.ts'))
    files['src/libs/index.ts'] = plan.bridge
  }
  const mocks = { ...plan.mocks }
  if (plan.csv) mocks['../../../assets/sss.csv?raw'] = 'export default ' + JSON.stringify(raw[plan.csv])
  return {
    files,
    body: bound.body,
    fixture: { symbol: plan.symbol, probe: plan.probe, mocks, inputs: [], title: plan.scope },
    line: original.line,
  }
}
async function verify(plan) {
  const raw = checkSource(plan.id)
  const { files, body, fixture, line } = bind(plan, raw)
  const path = plan.path,
    inputs = [...plan.cases, ...plan.controls]
  async function run(changes = {}, trace = false) {
    const program = await compileOperation(
      { path, files: { ...files, ...changes } },
      'observe',
      plan.params,
      fixture,
      trace ? body : undefined,
    )
    assert.ok(program.dependencies.includes(path), 'The target was not linked')
    const hits = []
    const values = replayModule(program, inputs, hits)
    if (trace)
      assert.ok(
        hits.length === inputs.length && hits.every(Boolean),
        'At least one invocation did not reach the target',
      )
    return values
  }
  const results = await run()
  assert.deepEqual(await run({}, true), results, 'Tracing changed the result')
  const altered = await run({
    [path]: replaceBody(files[path], body, '(()=>{throw Error("CONTROL")})()'),
  })
  assert.ok(
    altered.every((v, i) => JSON.stringify(v) !== JSON.stringify(results[i])),
    'Body knockout did not affect every observation',
  )
  const checks = [
    'pinned source',
    'entry for each input',
    'fresh forward/reverse guests',
    'trace parity',
    'body knockout',
  ]
  if (!plan.boundary) {
    assert.ok(
      results.every((r) => !(typeof r === 'object' && 'threw' in r)),
      'An exception cannot supply an answer',
    )
    assert.ok(
      plan.controls.length > 0 &&
        plan.controls.some(
          (_, i) => JSON.stringify(results[i + plan.cases.length]) !== JSON.stringify(results[0]),
        ),
      'No input sensitivity',
    )
    // A hit and an exception alone cannot exclude an answer returned by the
    // harness itself. Intervene on the target return and require the selected
    // output to follow it, without communicating the marker to the probe.
    const marker = -(100000000 + parseInt(digest(raw[path]).slice(0, 6), 16))
    const value =
      plan.flow === 'number'
        ? marker
        : plan.flow === 'handler'
          ? { status: marker, body: { status: 'marker' } }
          : { [plan.flow]: marker }
    const marked = await run({ [path]: replaceBody(files[path], body, JSON.stringify(value)) })
    assert.ok(
      marked.every((x) => (plan.flow === 'handler' ? x?.record?.status : x) === marker),
      'Reported value did not track the target',
    )
    checks.push('contrast input', 'target return intervention')
    for (const [file, symbol] of plan.supporting ?? []) {
      const node = inventory(file, raw[file]).get(symbol)
      assert.ok(node)
      const negative = await run({
        [file]: replaceBody(raw[file], node.body, '(()=>{throw Error("CONTROL")})()'),
      })
      assert.notDeepEqual(negative[0], results[0], 'Approval unchanged without ' + symbol)
      checks.push('dependency knockout ' + symbol)
    }
  }
  return {
    line,
    checks,
    rows: inputs.map((values, i) => ({
      purpose: i < plan.cases.length ? 'question' : 'control',
      input: Object.fromEntries(plan.params.map((p, j) => [p, values[j]])),
      observation: results[i],
    })),
  }
}
const records = []
for (const plan of plans) {
  const pin = pins[plan.id - 1]
  const details = {
    id: plan.id,
    repo: pin.repo,
    sha: pin.sha,
    path: plan.path,
    symbol: plan.symbol,
    scope: plan.scope,
    standIns: plan.standIns,
  }
  try {
    const data = await verify(plan)
    records.push({ ...details, ...data, label: plan.boundary ? 'Not checked' : 'Tested' })
  } catch (e) {
    records.push({ ...details, label: 'Not checked', error: String(e.message).slice(0, 260) })
  }
}
console.log(JSON.stringify(records, null, 2))
