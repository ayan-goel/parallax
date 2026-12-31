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
