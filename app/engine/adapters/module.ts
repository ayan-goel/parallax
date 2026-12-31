import { captureInGuest, readContext, type ObservationContext } from './context.ts'
import type { Scenario } from './scenarios.ts'
// Resolve only the supplied snapshot. The bundler has no filesystem fallback,
// no project config, no package scripts and no URL or native module loader.
import { build } from 'esbuild'
import path from 'node:path/posix'
import { getQuickJS } from 'quickjs-emscripten'
import type { Snapshot, Executable } from './contract.ts'
import { exactInteger, type Atom } from '../types.ts'
const vm = await getQuickJS()
export function candidates(spec: string, origin: string) {
  if (!spec.startsWith('.')) return []
  const key = path
    .normalize(path.join(path.dirname(origin), spec))
    .replace(/\.jsx?$/, '')
    .replace(/\/$/, '')
  if (key.startsWith('../') || path.isAbsolute(key)) return []
  return [
    key,
    key + '.ts',
    key + '.tsx',
    key + '.js',
    key + '.mts',
    key + '/index.ts',
    key + '/index.tsx',
    key + '/index.js',
  ]
}
export async function compileOperation(
  snapshot: Snapshot,
  symbol: string,
  parameters: string[],
  scenario?: Scenario,
  trace?: [number, number, boolean],
  defaultExport = false,
  capture?: string[],
): Promise<Executable> {
  if (!/^[A-Za-z_$][\w$]*$/.test(symbol)) throw Error('Operation cannot be bound to an entry point.')
  const used = new Set<string>()
  const output = await build({
    entryPoints: [snapshot.path],
    write: false,
    bundle: true,
    logLevel: 'silent',
    format: 'iife',
    globalName: 'parallaxGuest',
    platform: 'neutral',
    target: 'es2022',
    treeShaking: true,
    define: { 'process.env.NODE_ENV': '"production"' },
    plugins: [
      {
        name: 'snapshot',
        setup(b) {
          b.onResolve({ filter: /.*/ }, (e) => {
            if (e.kind === 'entry-point' && scenario?.steps)
              return { namespace: 'case', path: snapshot.path }
            if (e.kind !== 'entry-point' && scenario?.mocks && Object.hasOwn(scenario.mocks, e.path))
              return { namespace: 'double', path: e.path }
            if (e.kind !== 'entry-point' && scenario?.aliases && Object.hasOwn(scenario.aliases, e.path))
              return { namespace: 'memory', path: scenario.aliases[e.path] }
            if (
              e.kind !== 'entry-point' &&
              snapshot.bindings &&
              Object.hasOwn(snapshot.bindings, e.path)
            )
              return { namespace: 'memory', path: snapshot.bindings[e.path] }
            const file =
              e.kind === 'entry-point'
                ? snapshot.path
                : e.path.startsWith('.')
                  ? candidates(e.path, e.importer).find((f) => Object.hasOwn(snapshot.files, f))
                  : snapshot.files['node_modules/' + e.path + '/__entry']
            if (!file) throw Error('Dependency unavailable in the isolated snapshot: ' + e.path)
            return { namespace: 'memory', path: file }
          })
          // Keep the setup in a separate module so free test names cannot
          // accidentally capture private variables in the target module.
          b.onLoad({ namespace: 'case', filter: /.*/ }, () => ({
            contents: scenario!.probe + '\nexport { observe as __parallax };',
            loader: 'ts',
          }))
          b.onLoad({ namespace: 'double', filter: /.*/ }, (e) => ({
            contents: scenario!.mocks![e.path],
            loader: 'ts',
          }))
          b.onLoad({ namespace: 'memory', filter: /.*/ }, (e) => {
            let source = snapshot.files[e.path]
            if (typeof source !== 'string') throw Error('Missing module')
            if (e.path === snapshot.path && scenario) {
              if (trace) {
                const [start, end, block] = trace
                const marker =
                  'globalThis.__px_hit=true' +
                  (capture?.length &&
                  capture.length <= 6 &&
                  capture.every((k) => /^[a-zA-Z_][a-zA-Z0-9_]*$/.test(k))
                    ? ',globalThis.__px_observe(' +
                      JSON.stringify(capture) +
                      ',[' +
                      capture.join(',') +
                      '])'
                    : '')
                source = block
                  ? source.slice(0, start + 1) + marker + ';' + source.slice(start + 1)
                  : source.slice(0, start) +
                    '(' +
                    marker +
                    ',' +
                    source.slice(start, end) +
                    ')' +
                    source.slice(end)
              }
              if (!scenario.steps) source += '\n' + scenario.probe
            }
            used.add(e.path)
            return {
              loader: e.path.endsWith('x') ? 'tsx' : 'ts',
              contents:
                source +
                (!defaultExport && !scenario?.steps && e.path === snapshot.path
                  ? '\nexport { ' + symbol + ' as __parallax };'
                  : ''),
            }
          })
        },
      },
    ],
  }).catch((e) => {
    throw Error(e.errors?.[0]?.text || 'Could not link the selected module graph.')
  })
  const artifact = output.outputFiles[0].text
  if (artifact.length > 300000) throw Error('Bundle exceeds 300 KB.')
  return {
    language: 'typescript',
    symbol: scenario?.symbol ?? symbol,
    defaultExport,
    traced: !!trace,
    probe: !!scenario,
    artifact,
    parameters,
    dependencies: [...used],
  }
}
export function replayModule(
  program: Executable,
  inputs: Atom[][],
  hits?: boolean[],
  contexts?: (ObservationContext | undefined)[],
): Atom[] {
  const observed = observe(program, inputs, false, hits, contexts)
  return observed.map((value) => {
    if (value === null) throw Error('Unsupported result in strict replay.')
    return value
  })
}

// Only generated samples may record an unrepresentable result as missing.
// Recheck their common subset in strict mode to reject stateful dependencies
// on a discarded call. Rules, tracing and authored probes always stay strict.
export function comparable(left: Executable, right: Executable, inputs: Atom[][]) {
  const a = observe(left, inputs, true),
    b = observe(right, inputs, true)
  const points: Atom[][] = [],
    old: Atom[] = [],
    next: Atom[] = [],
    skipped: { point: Atom[]; before: boolean; after: boolean }[] = []
  for (const [i, row] of inputs.entries()) {
    const before = a[i],
      after = b[i]
    if (before === null || after === null) {
      skipped.push({ point: row, before: before === null, after: after === null })
      continue
    }
    points.push(row)
    old.push(before)
    next.push(after)
  }
  if (!points.length)
    throw Error('No common representable results. Try a scenario with a simpler output.')
  if (
    skipped.length &&
    (JSON.stringify(replayModule(left, points)) !== JSON.stringify(old) ||
      JSON.stringify(replayModule(right, points)) !== JSON.stringify(next))
  )
    throw Error('Results depend on omitted calls.')
  return { points, old, next, skipped }
}

// Snapshot only enumerable primitive data fields. Keep them tagged apart
// from thrown errors and validate the serialized boundary independently.
function validRecord(x: unknown) {
  if (!x || typeof x !== 'object' || !('record' in x) || Object.keys(x).length !== 1) return false
  const r = x.record
  if (!r || typeof r !== 'object' || Array.isArray(r)) return false
  const entries = Object.entries(r)
  return (
    entries.length > 0 &&
    entries.length <= 12 &&
    entries.every(
      ([k, v]) =>
        k.length <= 48 &&
        !['__proto__', 'constructor', 'prototype'].includes(k) &&
        (v === null ||
          Number.isFinite(v) ||
          typeof v === 'boolean' ||
          (typeof v === 'string' && v.length <= 128)),
    )
  )
}

function observe(
  program: Executable,
  inputs: Atom[][],
  allowMissing: boolean,
  hits?: boolean[],
  contexts?: (ObservationContext | undefined)[],
): (Atom | null)[] {
  for (const row of inputs)
    if (row.some((x, i) => exactInteger(x) !== !!program.bigints?.includes(i)))
      throw Error('Integer input binding changed.')
  // Separate WASM heaps have no Node bindings or network. Repeat in reverse
  // order to reject ordinary clock, randomness and module-state dependence.
  function run(points: Atom[][]) {
    const ctx = vm.newContext()
    const end = Date.now() + 850
    ctx.runtime.setInterruptHandler(() => Date.now() > end)
    ctx.runtime.setMemoryLimit(24 * 1024 * 1024)
    ctx.runtime.setMaxStackSize(384 * 1024)
    try {
      const start = ctx.evalCode(
        program.artifact +
          '\n;globalThis.__px_hit=false;globalThis.__answer=null;globalThis.__failed=false;' +
          (contexts ? captureInGuest : '') +
          `(async()=>{const values=[];for(const p of ${JSON.stringify(points)}){
 for(const index of ${JSON.stringify(program.dates ?? [])})p[index]=new Date(p[index]);
 for(const index of ${JSON.stringify(program.bigints ?? [])})p[index]=BigInt(p[index].bigint);
 globalThis.__px_hit=false;globalThis.__px_args=undefined;
 function save(v){values.push([__px_hit,v,${contexts ? 'globalThis.__px_args' : 'null'}])}
 let result;
 try{result=await parallaxGuest.${program.defaultExport ? 'default' : '__parallax'}(...p)}catch(e){
 if(e instanceof Error&&e.name!=='ReferenceError'&&e.message.length<=100){save({threw:e.name+' '+e.message});continue}
 throw e}
 function finite(x){return Number.isFinite(x)&&!Object.is(x,-0)}
 function record(x){
   if(x===null||typeof x!=="object"||Object.getPrototypeOf(x)!==Object.prototype)return null;
   const keys=Reflect.ownKeys(x);
   if(!keys.length||keys.length>12)return null;
   const out=Object.create(null);
   for(const key of keys){
     if(typeof key!=="string"||key.length>48||["__proto__","constructor","prototype"].includes(key))return null;
     const d=Object.getOwnPropertyDescriptor(x,key);
     if(!d.enumerable||!Object.hasOwn(d,"value"))return null;
     const v=d.value;
     if(!(v===null||finite(v)||typeof v==="boolean"||typeof v==="string"&&v.length<=128))return null;
     out[key]=v;
   }
   return {record:out}
 }
 if(typeof result==='bigint'&&result.toString().replace('-','').length<=128)save({bigint:result.toString()})
 else if(finite(result)||typeof result==='boolean'||typeof result==='string'&&result.length<=128||Array.isArray(result)&&result.length<=64&&(Array.from(result).every(finite)||Array.from(result).every(v=>typeof v==='string'&&v.length<=128)))save(result)
 else {const value=record(result);if(value||${allowMissing})save(value);else throw Error("Nonportable result")}
 }globalThis.__answer=JSON.stringify(values)})().catch(()=>{globalThis.__failed=true})`,
      )
      if (start.error) {
        start.error.dispose()
        throw Error('Module initialization failed in the isolated runtime.')
      }
      start.value.dispose()
      const jobs = ctx.runtime.executePendingJobs(10000)
      if (jobs.error) {
        jobs.error.dispose()
        throw Error('Unresolved asynchronous work.')
      }
      const out = ctx.evalCode(`if(__failed||!__answer)throw Error("Unobserved");__answer`)
      if (out.error) {
        out.error.dispose()
        throw Error(
          'Module requires unavailable runtime behavior, exceeded limits or returned an unsupported value.',
        )
      }
      const json = ctx.getString(out.value)
      out.value.dispose()
      if (json.length > 500000) throw Error('Too much evidence.')
      const values = JSON.parse(json)
      if (!Array.isArray(values) || values.length !== points.length)
        throw Error('Incomplete observations.')
      for (const row of values) {
        const x = row?.[1]
        if (
          !Array.isArray(row) ||
          row.length !== 3 ||
          typeof row[0] !== 'boolean' ||
          !(
            (allowMissing && x === null) ||
            typeof x === 'boolean' ||
            (typeof x === 'string' && x.length <= 128) ||
            Number.isFinite(x) ||
            (Array.isArray(x) &&
              x.length <= 64 &&
              (x.every(Number.isFinite) ||
                x.every((v: unknown) => typeof v === 'string' && v.length <= 128))) ||
            validRecord(x) ||
            exactInteger(x) ||
            (x && typeof x.threw === 'string' && Object.keys(x).length === 1)
          )
        )
          throw Error('Invalid sandbox result.')
      }
      return values as [boolean, Atom | null, unknown][]
    } finally {
      ctx.dispose()
    }
  }
  const output = run(inputs)
  if (JSON.stringify(output) !== JSON.stringify(run([...inputs].reverse()).reverse()))
    throw Error('Output depends on call order or runtime state.')
  if (program.traced && !output.some(([reached]) => reached)) throw Error('Probe missed its target.')
  contexts?.push(...output.map((row) => readContext(row[2])))
  hits?.push(...output.map(([reached]) => reached))
  return output.map(([, value]) => value)
}
