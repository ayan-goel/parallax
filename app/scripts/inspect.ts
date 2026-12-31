#!/usr/bin/env node
import { execFileSync } from 'node:child_process'
import { resolve, basename } from 'node:path'
import { parseArgs } from 'node:util'
import { collect } from '../server/collect.ts'
import { snapshot } from '../server/snapshot.ts'
import { scan } from '../server/run.ts'
import type { Finding } from '../engine/adapters/contract.ts'

// Treat both revisions as data. Never check them out, invoke their scripts
// or interpret a supplied path as an executable argument.
async function main() {
  const { values } = parseArgs({
    options: {
      repo: { type: 'string' },
      base: { type: 'string' },
      head: { type: 'string', default: 'HEAD' },
      json: { type: 'boolean' },
    },
  })
  if (!values.repo || !values.base) throw Error('Pass --repo DIR --base REV [--head REV] [--json].')
  const repo = resolve(values.repo)
  const git = (...args: string[]) =>
    execFileSync(
      'git',
      ['--no-replace-objects', '--literal-pathspecs', '-c', 'core.fsmonitor=false', ...args],
      {
        cwd: repo,
        encoding: 'utf8',
        timeout: 12000,
        maxBuffer: 8000000,
        env: {
          PATH: process.env.PATH,
          GIT_NO_LAZY_FETCH: '1',
          GIT_ALLOW_PROTOCOL: '',
          GIT_CONFIG_GLOBAL: '',
          GIT_CONFIG_NOSYSTEM: '1',
        },
        stdio: ['ignore', 'pipe', 'pipe'],
      },
    )
  if (git('rev-parse', '--show-prefix').trim()) throw Error('Expected the repository root.')
  function side(ref: string) {
    const sha = git('rev-parse', '--verify', '--end-of-options', ref + '^{commit}').trim()
    const paths = git('ls-tree', '-rz', '--full-tree', sha)
      .split('\0')
      .filter((s) => /^100(644|755) blob /.test(s))
      .map((s) => s.slice(s.indexOf('\t') + 1))
    const regular = new Set(paths)
    const read = async (path: string) => {
      if (!regular.has(path)) throw Error('Missing source.')
      return git('cat-file', 'blob', sha + ':' + path)
    }
    return { sha, paths, read }
  }
  const a = side(values.base),
    b = side(values.head)
  const name = basename(repo)
  const changed = git(
    'diff-tree',
    '-r',
    '--no-renames',
    '--no-commit-id',
    '--no-ext-diff',
    '--no-textconv',
    '--name-only',
    '-z',
    a.sha,
    b.sha,
    '--',
  )
    .split('\0')
    .filter(Boolean)
  const typescript = changed.filter((p) => /\.[cm]?tsx?$/i.test(p))
  const findings: Finding[] = [],
    examples = [],
    gaps: string[] = []
  if (!typescript.length) gaps.push('No changed TypeScript files.')
  for (const path of typescript) {
    if (typescript.indexOf(path) >= 40) {
      gaps.push(path + ' · over the 40-file budget')
      continue
    }
    try {
      const prepare = async (rev: ReturnType<typeof side>) =>
        rev.paths.includes(path)
          ? collect(await snapshot(path, rev.read), rev.paths, name, rev.read)
          : { path, files: {} }
      const job = { base: await prepare(a), head: await prepare(b) }
      const result = await scan(job)
      findings.push(...result.findings)
      gaps.push(...result.gaps)
      for (const f of result.comparisons)
        examples.push({
          path,
          symbol: f.result.name,
          inputs: f.result.checked,
          changed: f.result.changed,
          examples: f.result.changes.map((c) => c.examples[0]),
        })
    } catch (e) {
      gaps.push(path + ' · ' + (e as Error).message)
    }
  }
  const totals = Object.fromEntries(
    ['proven', 'tested', 'unchecked'].map((t) => [t, findings.filter((f) => f.tier === t).length]),
  )
  const code = gaps.length || totals.unchecked || !findings.length ? 2 : 0
  if (values.json)
    console.log(
      JSON.stringify({
        version: 1,
        base: a.sha,
        head: b.sha,
        release_authority: false,
        totals,
        findings,
        examples,
        gaps,
        unscoped: changed.filter((p) => !typescript.includes(p)),
        exit_code: code,
      }),
    )
  else {
    console.log('Observed change inventory · no release authority', totals)
    for (const f of findings)
      console.log(
        f.tier,
        JSON.stringify(f.path),
        f.line,
        JSON.stringify(f.symbol),
        JSON.stringify(f.reason),
      )
    for (const e of examples) if (e.changed) console.log(JSON.stringify(e))
    for (const gap of gaps) console.log('Not checked', JSON.stringify(gap))
  }
  process.exitCode = code
}
main().catch((e) => {
  console.error(e.message)
  process.exitCode = 3
})
