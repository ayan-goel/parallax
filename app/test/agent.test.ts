import test from 'node:test'
import assert from 'node:assert/strict'
import { writeFileSync, mkdtempSync, mkdirSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { execFileSync, spawnSync } from 'node:child_process'
import { presets } from '../engine/examples.ts'
test('agent runs on an ordinary checkout and detects a protected example before commit', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'parallax-agent-'))
  try {
    const repo = join(tmp, 'app'),
      rules = join(tmp, 'rules.json'),
      file = join(repo, 'src/shipping.ts')
    mkdirSync(join(repo, 'src'), { recursive: true })
    const { before, after } = presets['Shipping fees']
    writeFileSync(file, before)
    const git = (...args: string[]) =>
      execFileSync(
        'git',
        [
          '-c',
          'user.name=ayan-goel',
          '-c',
          'user.email=agoel320@gatech.edu',
          '-c',
          'hook.blob-trailers.enabled=false',
          ...args,
        ],
        { cwd: repo },
      )
    git('init', '-q')
    git('add', '.')
    git('commit', '-qm', 'Synthetic test')
    writeFileSync(
      rules,
      JSON.stringify({
        version: 1,
        repository: 'test/app',
        revision: 3,
        rules: [
          {
            active: true,
            operation: 'shipping',
            id: 'boundary',
            path: 'src/shipping.ts',
            reason: 'At exactly $100',
            points: [{ input: { subtotal: 100, member: true }, expected: 8 }],
          },
        ],
      }),
    )
    function run() {
      const r = spawnSync(
        process.execPath,
        ['scripts/check.ts', '--repo', repo, '--rules', rules, '--json'],
        { encoding: 'utf8', timeout: 16000 },
      )
      assert.ok(r.stdout, r.stderr)
      const output = JSON.parse(r.stdout)
      assert.equal(output.exit_code, r.status)
      return output
    }
    assert.equal(run().exit_code, 0)
    writeFileSync(file, after)
    const violation = run()
    assert.equal(violation.exit_code, 1)
    assert.equal(violation.checks[0].first.actual, 0)
    writeFileSync(file, before.replace('return 8', 'return member ? 8 : 9'))
    assert.equal(run().exit_code, 2)
  } finally {
    rmSync(tmp, { recursive: true, force: true })
  }
})

test('a versioned simulated form runs on the checkout and refuses an older reader contract', async () => {
  const { mapFile } = await import('../engine/adapters/catalog.ts')
  const { createRule } = await import('../server/catalog.ts')
  const { Store } = await import('../server/store.ts')
  const { exportVersion } = await import('../engine/rules.ts')
  const tmp = mkdtempSync(join(tmpdir(), 'parallax-state-')),
    db = new Store(':memory:')
  try {
    const repo = join(tmp, 'repo'),
      rules = join(tmp, 'rules.json'),
      path = 'quote.tsx'
    mkdirSync(repo)
    const src = `import {useState} from 'react'
 export function Sale(){
 const [amount,setAmount]=useState<number>(10)
 const [fee,setFee]=useState(0)
 const calculateFee=()=>{setFee(amount*0.1)}
 return <div/>
 }`
    writeFileSync(join(repo, path), src)
    const git = (...args: string[]) =>
      execFileSync(
        'git',
        [
          '-c',
          'user.name=ayan-goel',
          '-c',
          'user.email=agoel320@gatech.edu',
          '-c',
          'hook.blob-trailers.enabled=false',
          ...args,
        ],
        { cwd: repo },
      )
    git('init', '-q')
    git('add', '.')
    git('commit', '-qm', 'Synthetic form')
    const items = await mapFile({ path, files: { [path]: src } })
    const space = db.load('1', 'test/checkout')
    const index = items.findIndex((i) => i.name === 'Sale.calculateFee')
    const map = {
      sha: git('rev-parse', 'HEAD').toString().trim(),
      updated: 'now',
      branch: 'test',
      paths: [path],
      scanned: [path],
      gaps: [],
      items,
    }
    createRule(
      space,
      map,
      { index, example: 0, sha: map.sha, reason: 'Keep the fee in this form' },
      'You',
      true,
    )
    function run(version: number) {
      writeFileSync(
        rules,
        JSON.stringify({ version, revision: 1, rules: space.rules, repository: space.name }),
      )
      return spawnSync(
        process.execPath,
        ['scripts/check.ts', '--repo', repo, '--rules', rules, '--json'],
        { encoding: 'utf8', timeout: 26000 },
      )
    }
    const v = exportVersion(space.rules)
    assert.equal(run(3).status, 3)
    const clean = run(v)
    assert.equal(JSON.parse(clean.stdout).checks[0].failed, 0)
    writeFileSync(join(repo, path), src.replace('0.1', '0.2'))
    const changed = run(v)
    assert.equal(changed.status, 1, changed.stdout)
    assert.equal(JSON.parse(changed.stdout).checks[0].failed, 1)
  } finally {
    db.db.close()
    rmSync(tmp, { recursive: true, force: true })
  }
})

test('an exported Codex call catches a real edit without consulting the planner or trusting an old export', async () => {
  const { scenarioFor } = await import('../engine/agent/replay.ts')
  const { exportVersion } = await import('../engine/rules.ts')
  const tmp = mkdtempSync(join(tmpdir(), 'parallax-example-'))
  try {
    const repo = join(tmp, 'repo'),
      policy = join(tmp, 'rules.json')
    mkdirSync(repo)
    const file = join(repo, 'billing.ts')
    const before = 'export function fee(row:{amount:number}){return {charge:row.amount/10}}'
    writeFileSync(file, before)
    const git = (...args: string[]) =>
      execFileSync(
        'git',
        [
          '-c',
          'user.name=ayan-goel',
          '-c',
          'user.email=agoel320@gatech.edu',
          '-c',
          'hook.blob-trailers.enabled=false',
          ...args,
        ],
        { cwd: repo },
      )
    git('init', '-q')
    git('add', '.')
    git('commit', '-qm', 'Synthetic receipt')
    const fixture = scenarioFor({
      mode: 'module',
      path: 'billing.ts',
      symbol: 'fee',
      line: 1,
      question: 'How much is the fee on 100?',
      args: [{ amount: 100 }],
      state: {},
      receiver: {},
      helpers: [],
      field: ['charge'],
      capture: '',
      meaning: 'Charge',
      assumptions: [],
    })
    const rule: import('../engine/rules.ts').Rule = {
      path: 'billing.ts',
      operation: 'fee',
      lang: 'typescript',
      fixture,
      active: true,
      unit: 'plain',
      scope: 'one',
      id: 'charge',
      owner: 'Test',
      decision: 'Intended',
      created: 'time',
      source: 'base',
      reason: 'Check the charge',
      points: [{ input: { example: 1 }, expected: 10 }],
    }
    function run(version: number) {
      writeFileSync(
        policy,
        JSON.stringify({ version, revision: 1, repository: 'mock/billing', rules: [rule] }),
      )
      return spawnSync(
        process.execPath,
        ['scripts/check.ts', '--repo', repo, '--rules', policy, '--json'],
        { encoding: 'utf8', timeout: 30000 },
      )
    }
    assert.equal(exportVersion([rule]), 5)
    assert.equal(run(4).status, 3)
    const result = run(5)
    assert.equal(result.status, 0, result.stdout)
    writeFileSync(file, before.replace('/10', '/5'))
    const violation = run(5)
    assert.equal(violation.status, 1, violation.stdout)
    assert.equal(JSON.parse(violation.stdout).checks[0].first.actual, 20)
  } finally {
    rmSync(tmp, { recursive: true, force: true })
  }
})
