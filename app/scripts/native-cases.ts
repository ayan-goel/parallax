#!/usr/bin/env node
// Local operator tool only. Neither the browser nor the web server can
// select an image, start Docker or add dependencies to an analysis.
import { parseArgs } from 'node:util'
import { createHash } from 'node:crypto'
import { readFileSync, statSync, writeFileSync, mkdirSync, realpathSync } from 'node:fs'
import { join, resolve, relative } from 'node:path'
import { execFileSync } from 'node:child_process'
import { lockedFiles, type Pins } from './sandbox/locked.ts'
import { executeBatch } from './sandbox/docker.ts'
import { compileOperation } from '../engine/adapters/module.ts'
import { inventory } from '../engine/adapters/typescript.ts'
import { testCases } from '../engine/adapters/cases.ts'
import { collect } from '../server/collect.ts'
import { snapshot } from '../server/snapshot.ts'

const hash = (s: string) => createHash('sha256').update(s).digest('hex')
function revision(repo: string, revision: string) {
  const git = (...args: string[]) =>
    execFileSync(
      'git',
      ['--no-replace-objects', '--literal-pathspecs', '-c', 'core.fsmonitor=false', ...args],
      {
        encoding: 'utf8',
        timeout: 10000,
        maxBuffer: 8000000,
        cwd: repo,
        env: {
          PATH: process.env.PATH,
          GIT_CONFIG_NOSYSTEM: '1',
          GIT_CONFIG_GLOBAL: '',
          GIT_NO_LAZY_FETCH: '1',
          GIT_ALLOW_PROTOCOL: '',
        },
        stdio: ['ignore', 'pipe', 'pipe'],
      },
    )
  const sha = git('rev-parse', '--verify', '--end-of-options', revision + '^{commit}').trim()
  const paths = git('ls-tree', '-rz', '--full-tree', sha)
    .split('\0')
    .filter((s) => /^100(644|755) blob /.test(s))
    .map((s) => s.slice(s.indexOf('\t') + 1))
  const files = new Set(paths)
  const read = async (path: string) => {
    if (!files.has(path)) throw Error('Expected a regular committed input.')
    return git('cat-file', 'blob', sha + ':' + path)
  }
  return { sha, paths, read }
}
async function main() {
  const { values } = parseArgs({
    options: {
      repo: { type: 'string' },
      path: { type: 'string' },
      base: { type: 'string', default: 'HEAD' },
      head: { type: 'string' },
      image: { type: 'string' },
      pins: { type: 'string' },
      cache: { type: 'string' },
      prepare: { type: 'boolean' },
    },
  })
  if (!values.repo || !values.path || !values.image || !/^sha256:[0-9a-f]{64}$/.test(values.image))
    throw Error(
      'Supply --repo DIR --path PATH --image sha256:ID with optional --base REV --head REV --pins FILE --cache DIR.',
    )
  const root = realpathSync(values.repo)
  const outside = (path: string) => {
    const rel = relative(root, realpathSync(path))
    if (!rel.startsWith('../')) throw Error('Keep operator inputs outside the project.')
  }
  const a = revision(root, values.base)
  const b = values.head ? revision(root, values.head) : undefined
  let modules: Record<string, string> = {}
  let digest
  if (values.pins || values.cache || values.prepare) {
    if (!values.pins || !values.cache) throw Error('Supply both --pins and --cache.')
    outside(values.pins)
    const manifest = readFileSync(values.pins, 'utf8'),
      pins: Pins = JSON.parse(manifest)
    digest = hash(manifest)
    if (!['pnpm-lock.yaml', 'package-lock.json'].includes(pins.lock))
      throw Error('Unsupported dependency lock.')
    const lock = await a.read(pins.lock)
    if (b && lock !== (await b.read(pins.lock)))
      throw Error('Dependency lock changed. Review each environment separately.')
    const cache = resolve(values.cache)
    if (values.prepare) mkdirSync(cache, { recursive: true, mode: 0o700 })
    outside(cache)
    const pending = new Map<string, Buffer>()
    modules = await lockedFiles(pins, lock, async (name, url) => {
      const file = join(cache, name + '.tgz')
      if (values.prepare) {
        const response = await fetch(url, {
          credentials: 'omit',
          redirect: 'error',
          signal: AbortSignal.timeout(10000),
        })
        if (!response.ok || !response.body) throw Error('Public package unavailable.')
        const chunks: Buffer[] = []
        let size = 0
        for await (const x of response.body as any) {
          if ((size += x.length) > 2000000) throw Error('Oversize dependency.')
          chunks.push(Buffer.from(x))
        }
        const bytes = Buffer.concat(chunks)
        pending.set(file, bytes)
        return new Response(bytes)
      }
      if (!statSync(file).isFile() || statSync(file).size > 2000000)
        throw Error('Expected a small cached dependency.')
      return new Response(readFileSync(file))
    })
    if (values.prepare) {
      for (const [path, data] of pending) writeFileSync(path, data, { flag: 'wx', mode: 0o600 })
      console.log(JSON.stringify({ stage: 'prepared', manifest: digest, archives: pending.size }))
      return
    }
  }
  const path = values.path
  async function prepare(r: ReturnType<typeof revision>) {
    const view = await collect(await snapshot(path, r.read), r.paths, root.split('/').at(-1)!, r.read)
    Object.assign(view.files, modules)
    return view
  }
  const base = await prepare(a),
    head = b ? await prepare(b) : undefined
  const batch = [],
    plans = [],
    gaps = []
  const inventoryA = inventory(path, base.files[path])
  const selected = testCases(base, new Set(inventoryA.keys()))
  for (const plan of selected) {
    const pair = []
    try {
      for (const side of head ? [base, head] : [base]) {
        const operation = inventory(path, side.files[path]).get(plan.symbol)
        if (!operation) throw Error('Missing entry')
        const plain = await compileOperation(side, 'observe', ['step'], plan)
        const traced = await compileOperation(side, 'observe', ['step'], plan, operation.body)
        pair.push({ plain: plain.artifact, traced: traced.artifact, count: plan.inputs.length })
      }
      plans.push({ plan, index: batch.length })
      batch.push(...pair)
    } catch {
      gaps.push(plan.symbol + ' · incomplete module graph or operation mapping')
    }
  }
  const outputs = batch.length ? executeBatch(values.image, batch) : []
  if (!Array.isArray(outputs) || outputs.length !== batch.length) throw Error('Incomplete guest output.')
  const results: {
    symbol: string
    tier: 'tested'
    probe: string
    cases: { test: string; line: number; before: unknown; after?: unknown; changed?: boolean }[]
  }[] = []
  for (const { plan, index } of plans) {
    const cases = []
    const valid = (v: unknown) =>
      (typeof v === 'string' && v.length <= 128) || typeof v === 'boolean' || Number.isFinite(v)
    for (const [i, step] of plan.steps!.entries()) {
      const before = outputs[index]?.[i],
        after = head ? outputs[index + 1]?.[i] : undefined
      if (!valid(before) || (head && !valid(after))) {
        gaps.push(plan.symbol + ' · no reproducible observation at ' + step.path + '#' + step.line)
        continue
      }
      cases.push({
        test: step.path,
        line: step.line,
        before,
        after,
        changed: head ? before !== after : undefined,
      })
    }
    if (cases.length)
      results.push({ symbol: plan.symbol, tier: 'tested', probe: hash(plan.probe), cases })
  }
  // Added or removed functions must never disappear from a paired report.
  const symbols = new Set([
    ...inventoryA.keys(),
    ...(head ? inventory(path, head.files[path]).keys() : []),
  ])
  const unchecked = [...symbols].filter((name) => !results.some((x) => x.symbol === name))
  console.log(
    JSON.stringify(
      {
        version: 1,
        scope: 'Selected test setups and assertion expressions only',
        release_authority: false,
        path,
        base: a.sha,
        head: b?.sha,
        image: values.image,
        manifest: digest,
        results,
        unchecked,
        gaps,
      },
      null,
      2,
    ),
  )
  process.exitCode = gaps.length || unchecked.length || !results.length ? 2 : 0
}
main().catch((e) => {
  console.error('Native test evidence unavailable:', e.message)
  process.exitCode = 3
})
