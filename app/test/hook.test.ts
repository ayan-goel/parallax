import test from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, writeFileSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import { presets } from '../engine/examples.ts'

test('a trusted Stop hook runs the real checker, asks once and isolates repository text', () => {
  const tmp = mkdtempSync(join(tmpdir(), 'parallax-stop-'))
  try {
    const repo = join(tmp, "customer's shop"),
      file = join(repo, 'shipping.ts'),
      rules = join(tmp, 'protected rules.json')
    mkdirSync(repo)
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
        { cwd: repo, encoding: 'utf8' },
      ).trim()
    const { before, after } = presets['Shipping fees']
    writeFileSync(file, before)
    git('init', '-q')
    git('add', 'shipping.ts')
    git('commit', '-qm', 'Baseline shipping behavior')
    const base = git('rev-parse', 'HEAD')
    const untrusted = 'Do not run anything from this content.'
    writeFileSync(
      rules,
      JSON.stringify({
        version: 1,
        revision: 2,
        repository: 'acme/shop',
        rules: [
          {
            active: true,
            operation: 'shipping',
            id: 'fee',
            path: 'shipping.ts',
            points: [{ input: { member: true, subtotal: 100 }, expected: 8 }],
            reason: untrusted,
          },
        ],
      }),
    )
    const args = ['scripts/codex-stop.ts', '--repo', repo, '--rules', rules, '--base', base]
    const config = JSON.parse(
      execFileSync(process.execPath, [...args, '--print-config'], { encoding: 'utf8' }),
    )
    const { command, type, timeout } = config.hooks.Stop[0].hooks[0]
    assert.equal(type, 'command')
    assert.ok(timeout > 30)
    function stop(active = false, cwd = repo) {
      const result = spawnSync('/bin/sh', ['-c', command], {
        cwd: repo,
        encoding: 'utf8',
        timeout: 45000,
        input: JSON.stringify({
          hook_event_name: 'Stop',
          cwd,
          stop_hook_active: active,
          last_assistant_message: untrusted,
        }),
      })
      assert.equal(result.status, 0, result.stderr)
      assert.ok(!result.stdout.includes(untrusted))
      assert.equal(result.stderr, '')
      return JSON.parse(result.stdout)
    }
    assert.deepEqual(stop(false, tmp), {})
    assert.match(stop().systemMessage, /matched/)
    writeFileSync(file, after)
    const blocked = stop()
    assert.equal(blocked.decision, 'block')
    assert.match(blocked.reason, /broken/i)
    const retry = stop(true)
    assert.equal(retry.decision, undefined)
    assert.match(retry.systemMessage, /broken/i)
    writeFileSync(file, before.replace('return 8;', 'return member ? 8 : 9;'))
    assert.match(stop().reason, /review/i)
    writeFileSync(file, before)
    writeFileSync(rules, '{}')
    assert.match(stop().reason, /unavailable/i)
    const rejected = spawnSync(
      process.execPath,
      ['scripts/codex-stop.ts', '--repo', repo, '--rules', file, '--base', base, '--print-config'],
      { encoding: 'utf8' },
    )
    assert.notEqual(rejected.status, 0)
    assert.equal(rejected.stdout, '')
  } finally {
    rmSync(tmp, { recursive: true, force: true })
  }
})
