import {
  readFileSync as read,
  existsSync as exists,
  writeFileSync as write,
  readdirSync as ls,
} from 'node:fs'
import { join, dirname, basename, relative } from 'node:path'
import { spawnSync } from 'node:child_process'
import { generate } from '/study/.caller/probe.mjs'
// This research entry point consumes only the fixed work directory inside
// a separate offline container. The launcher enforces CPU, memory and isolation.
if (
  !exists('/.dockerenv') ||
  process.getuid() !== 1000 ||
  ls('/sys/class/net').some((i) => i !== 'lo')
)
  throw Error('Offline study container required')
const plan = JSON.parse(read('/study/.caller/plan.json'))
const [mode, prefix] = process.argv.slice(2)
if (
  !['suite', 'first', 'trace', 'second', 'profiler'].includes(mode) ||
  !/^(?:[a-zA-Z0-9_-]+\/)*$/.test(prefix) ||
  plan.tests.some((t) => t.file.split('/').some((part) => !part || part === '.' || part === '..'))
)
  throw Error('Expected a selected test within the study root')
const local = (p) => (p.startsWith(prefix) ? p.slice(prefix.length) : null)
const root = '/study'
const tests = plan.tests.map((t) => ({ ...t, file: local(t.file) })).filter((t) => t.file)
const chosen = plan.targets.map(local).filter(Boolean)
const existsPath = (p) => p && exists(join(root, p))
const conf = (p) => JSON.parse(read(join(root, p, 'package.json'), 'utf8'))
function parent(f, p) {
  let d = dirname(f)
  for (;;) {
    if (existsPath(join(d, p))) return d
    if (d === '.') return
    d = dirname(d)
  }
}
const selected = tests[0]
const pkg = selected && parent(selected.file, 'package.json')
const rows = [],
  logs = []
const traced = mode === 'trace' || mode === 'profiler'
const raw = mode === 'suite'
function invoke(args, dir, coverage = false) {
  const env = {
    ...process.env,
    PATH: [join(root, dir, 'node_modules/.bin'), '/study/node_modules/.bin', process.env.PATH].join(
      ':',
    ),
    CI: '1',
    DO_NOT_TRACK: '1',
    NO_UPDATE_NOTIFIER: '1',
    TZ: 'UTC',
    LANG: 'C.UTF-8',
  }
  if (coverage) env.NODE_V8_COVERAGE = '/tmp/v8'
  const cmd = spawnSync(args[0], args.slice(1), {
    env,
    cwd: join(root, dir),
    encoding: 'utf8',
    timeout: 70000,
    maxBuffer: 2000000,
  })
  const log = ((cmd.stderr || '') + '\n' + (cmd.stdout || '')).replace(/\x1b\[[;\d]+m/g, '')
  logs.push({
    dir,
    runner: args[0],
    rc: cmd.status,
    signal: cmd.signal,
    error: cmd.error?.code,
    detail: log.slice(0, 800),
    last: log.slice(-520),
  })
  return cmd.status === 0
}
function run() {
  if (pkg === undefined) return 'no-package'
  const js = conf(pkg)
  const binary = (name) => parent(selected.file, 'node_modules/.bin/' + name)
  let engine
  if (binary('vitest') !== undefined) engine = 'vitest'
  else if (binary('vp') !== undefined) engine = 'vp'
  else if (binary('jest') !== undefined) engine = 'jest'
  else if (/\bnode\s+[^ ]+\.js\b/.test(js.scripts?.test || '')) engine = 'node'
  else return 'runner-missing'
  const isSame = (t) =>
    parent(t.file, 'package.json') === pkg && dirname(t.file) === dirname(selected.file)
  const use = tests.filter(isSame)
  const group = use.filter(
    (t, i) =>
      i === 0 ||
      plan.targets.some((p) => basename(p).split('.')[0] === basename(t.file).split('.')[0]),
  )
  const original = use.filter((t) => existsPath(t.file))
  const targets = raw ? (original.length ? original.slice(0, 2) : []) : group
  if (!targets.length) return 'missing-caller'
  const files = []
  for (const [idx, t] of targets.entries()) {
    if (!existsPath(dirname(t.file))) continue
    if (raw) {
      files.push(t.file)
      continue
    }
    const gen = generate(t.code, t.file, plan.question, false, mode === 'profiler')
    const alt = generate(t.code, t.file, plan.question, true, mode === 'profiler')
    for (const [v, driver] of [...new Set([gen, alt])].entries()) {
      const title = 'caller' + idx + '_' + v
      const path = join(dirname(t.file), title + '.' + basename(t.file))
      if (existsPath(path)) throw Error('Existing caller path')
      write(
        join(root, path),
        driver.replace('JSON.stringify([line,x]', 'JSON.stringify(["' + title + '",line,x]'),
      )
      rows.push({ title, original: t.file, variant: v })
      files.push(path)
    }
  }
  if (!files.length) return 'missing-caller'
  // A workspace dependency may publish only its compiled entry. Build its
  // declared TypeScript graph offline before trying the test entry point.
  for (const d of existsPath('packages') ? ls('packages') : []) {
    const w = join('packages', d)
    if (!existsPath(join(w, 'package.json'))) continue
    const data = conf(w)
    if (!data.name || !targets.some((t) => t.code.includes(data.name))) continue
    if (
      data.main?.includes('dist/') &&
      !existsPath(join(w, data.main)) &&
      /^tsc\b/.test(data.scripts?.build || '')
    )
      invoke(['tsc', '-p', 'tsconfig.json'], w)
  }
  if (engine === 'node' && /\btsc\b/.test(js.scripts?.build ?? ''))
    invoke(['npm', 'run', 'build', '--ignore-scripts'], pkg)
  const list = files.map((p) => relative(join(root, pkg), join(root, p)))
  let args
  if (engine === 'vitest')
    args = ['vitest', 'run', '--maxWorkers=1', '--no-file-parallelism', ...list]
  if (engine === 'vp') args = ['vp', 'test', 'run', '--maxWorkers=1', ...list]
  if (engine === 'node') args = ['node', list[0]]
  if (engine === 'jest') {
    const config =
      files.some((f) => f.includes('/int/')) && existsPath(join(pkg, 'test/jest-int.json'))
        ? ['--config', 'test/jest-int.json']
        : []
    args = ['jest', '--runInBand', '--forceExit', ...config, '--runTestsByPath', ...list]
  }
  return invoke(args, pkg, traced) ? 'completed' : 'runner-failure'
}
const result = run()
const observed = exists('/tmp/observed.jsonl')
  ? read('/tmp/observed.jsonl', 'utf8')
      .trim()
      .split('\n')
      .slice(0, 1600)
      .map((s) => JSON.parse(s))
  : []
const executed = {}
if (traced && exists('/tmp/v8'))
  for (const f of ls('/tmp/v8')) {
    if (!f.endsWith('.json')) continue
    let modules
    try {
      modules = JSON.parse(read('/tmp/v8/' + f)).result
    } catch {
      continue
    }
    for (const mod of modules) {
      if (!mod.url.includes('/study/') || mod.url.includes('/node_modules/')) continue
      const path = mod.url.split('/study/').pop().split('?')[0]
      const hit = mod.functions.filter((fn) => fn.ranges[0]?.count > 0)
      if (hit.length)
        executed[path] = hit
          .map((fn) => fn.functionName)
          .filter(Boolean)
          .slice(0, 150)
    }
  }
const steps = exists('/tmp/paths.jsonl')
  ? read('/tmp/paths.jsonl', 'utf8')
      .trim()
      .split('\n')
      .map((s) => JSON.parse(s))
  : []
for (const [, seen] of steps)
  for (const [p, names] of Object.entries(seen))
    executed[p] = [...new Set([...(executed[p] || []), ...names])]
console.log(
  JSON.stringify({
    result,
    rows,
    observed,
    executed,
    logs,
    steps,
    selected: tests[0]?.file,
    chosen,
  }),
)
