#!/usr/bin/env node
import { httpAdvisor } from '../engine/advisory.ts'
// A read-only preflight. Always run the trusted Parallax checkout, never
// install this hook or load its policy from the proposed revision.
import { execFileSync } from 'node:child_process'
import { resolve, join } from 'node:path'
import { readFileSync, lstatSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { snapshot } from '../server/snapshot.ts'
import { collect } from '../server/collect.ts'
import { scan, check } from '../server/run.ts'
import { requiresV3, type Rule } from '../engine/rules.ts'
import { equal } from '../engine/types.ts'

async function main() {
  const { values } = parseArgs({
    options: {
      repo: { type: 'string' },
      rules: { type: 'string' },
      base: { type: 'string', default: 'HEAD' },
      json: { type: 'boolean' },
      explain: { type: 'boolean' },
    },
  })
  if (!values.rules || !values.repo)
    throw Error('Supply --repo DIR --rules FILE from the rulebook export and optionally --base HEAD.')
  const root = resolve(values.repo)
  const git = (...args: string[]) =>
    execFileSync(
      'git',
      ['--no-replace-objects', '--literal-pathspecs', '-c', 'core.fsmonitor=false', ...args],
      {
        encoding: 'utf8',
        cwd: root,
        timeout: 10000,
        maxBuffer: 4 * 1024 * 1024,
        env: {
          PATH: process.env.PATH,
          GIT_NO_LAZY_FETCH: '1',
          GIT_ALLOW_PROTOCOL: '',
          GIT_CONFIG_NOSYSTEM: '1',
          GIT_CONFIG_GLOBAL: '',
        },
        stdio: ['ignore', 'pipe', 'pipe'],
      },
    )
  if (git('rev-parse', '--show-prefix').trim()) throw Error('Choose a repository root.')
  const base = git('rev-parse', '--verify', '--end-of-options', values.base + '^{commit}').trim()
  const raw = readFileSync(values.rules, 'utf8')
  if (raw.length > 8000000) throw Error('Export is too large.')
  const policy = JSON.parse(raw)
  if (
    ![1, 2, 3, 4, 5].includes(policy.version) ||
    !Array.isArray(policy.rules) ||
    !policy.rules.length ||
    policy.rules.some(
      (r: Rule) =>
        !r.active ||
        !r.points?.length ||
        !r.path ||
        !r.operation ||
        (r.lang && r.lang !== 'typescript') ||
        (r.fixture?.agent && policy.version < 5) ||
        (r.fixture?.recipe &&
          (policy.version < 4 ||
            !['record', 'form', 'setting', 'schedule'].includes(r.fixture.recipe))) ||
        (policy.version < 3 && requiresV3(r)) ||
        (policy.version === 1 && (r.limit?.direction === 'lower' || r.limit?.isolated)),
    )
  )
    throw Error('Expected an active TypeScript rule export, version 1, 2, 3, 4 or 5.')
  const rules: Rule[] = policy.rules
  const changed = new Set(
    [
      ...git(
        'diff',
        '--no-textconv',
        '--no-ext-diff',
        '--no-renames',
        '--name-only',
        '-z',
        base,
        '--',
      ).split('\0'),
      ...git('ls-files', '--others', '--exclude-standard', '-z').split('\0'),
    ].filter((p) => /\.[cm]?tsx?$/.test(p)),
  )
  const paths = Array.from(new Set([...rules.map((r) => r.path), ...changed]))
  const beforePaths = git('ls-tree', '--name-only', '-r', '-z', base).split('\0')
  const afterPaths = git('ls-files', '--cached', '--others', '--exclude-standard', '-z').split('\0')
  const before = async (p: string) => git('show', base + ':' + p)
  const after = async (p: string) => {
    let at = root
    for (const part of p.split('/')) {
      if (!part || part === '..' || part === '.' || part.includes('\\') || part === '.git')
        throw Error('Unsafe path')
      at = join(at, part)
      if (lstatSync(at).isSymbolicLink()) throw Error('Symlink input')
    }
    const stat = lstatSync(at)
    if (!stat.isFile() || stat.size > 240000) throw Error('Missing or oversized source')
    return readFileSync(at, 'utf8')
  }
  const issues: string[] = [],
    checks = [],
    pending = []
  let config
  if (beforePaths.includes('.parallax/typescript.json'))
    config = JSON.parse(await before('.parallax/typescript.json'))
  const name = String(policy.repository).split('/').at(-1)!.trim()
  for (const path of paths) {
    const targets = rules.filter((r) => r.path === path)
    try {
      const pair = {
        base: await collect(await snapshot(path, before), beforePaths, name, before),
        head: await collect(await snapshot(path, after), afterPaths, name, after),
        watch: targets.map((r) => r.operation),
        scenarios: [
          ...targets.flatMap((r) => (r.fixture ? [r.fixture] : [])),
          ...(config?.scenarios?.filter((s: { path: string }) => s.path === path) ?? []),
        ],
      }
      const result = await scan(pair)
      issues.push(
        ...result.gaps,
        ...result.findings
          .filter((f) => f.tier === 'unchecked')
          .map((f) => path + ' ' + f.symbol + ' · ' + f.reason),
      )
      for (const f of result.comparisons) {
        const selected = targets.filter((r) => r.operation === f.result.name)
        const verified = await check(f.after, selected, f.runner)
        checks.push(
          ...verified.map((v) => ({ ...v, path, reason: selected.find((r) => r.id === v.id)?.reason })),
        )
        if (changed.has(path)) {
          const unclassified = f.result.changes
            .flatMap((c) => c.rows)
            .filter(
              (row) =>
                !selected.some((r) =>
                  r.points.some(
                    (p) =>
                      JSON.stringify(p.input) === JSON.stringify(row.input) &&
                      equal(p.expected, row.after),
                  ),
                ),
            )
          if (unclassified.length)
            pending.push({
              path,
              symbol: f.result.name,
              count: unclassified.length,
              example: unclassified[0],
            })
        }
      }
    } catch {
      issues.push(path + ' · unavailable or unsupported revision.')
    }
  }
  for (const rule of rules)
    if (!checks.some((v) => v.id === rule.id)) issues.push('No replay for ' + rule.id)
  const code = checks.some((v) => v.failed)
    ? 1
    : issues.length || pending.length || checks.some((v) => v.gap)
      ? 2
      : 0
  const report = {
    version: 1,
    target: 'agent_preflight',
    base,
    rulebook_revision: policy.revision,
    exit_code: code,
    release_authority: false,
    checks,
    issues,
    pending,
  }
  let advisory: string | undefined
  if (values.explain && pending.length) {
    try {
      const url = process.env.ADVISOR_URL,
        model = process.env.ADVISOR_MODEL
      if (!url || !model) throw Error('Configure ADVISOR_URL and ADVISOR_MODEL on the trusted host.')
      const { path, symbol, example } = pending[0]
      advisory = await httpAdvisor(url, model).explain({ path, symbol, example })
    } catch {
      advisory = 'Optional explanation unavailable. The deterministic result is unchanged.'
    }
  }
  if (values.json) console.log(JSON.stringify({ ...report, advisory }))
  else {
    console.log(['Saved examples matched', 'Rule broken', 'Review needed'][code] + ' · preflight only')
    for (const row of checks)
      console.log(
        row.path,
        row.id,
        row.reason,
        row.gap ?? (row.failed ? 'Failed ' + JSON.stringify(row.first) : row.checked + ' checks passed'),
      )
    for (const p of pending) console.log('New behavior', p.path, p.count, JSON.stringify(p.example))
    for (const issue of issues) console.log('Not checked', JSON.stringify(issue))
    if (advisory) console.log('AI suggestion only', JSON.stringify(advisory))
  }
  process.exitCode = code
}
main().catch((e) => {
  console.error('Cannot run preflight:', e.message)
  process.exitCode = 3
})
