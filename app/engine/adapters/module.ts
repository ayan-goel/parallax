import type { Scenario } from './scenarios.ts'
// Resolve only the supplied snapshot. The bundler has no filesystem fallback,
// no project config, no package scripts and no URL or native module loader.
import { build } from 'esbuild'
import path from 'node:path/posix'
import { getQuickJS } from 'quickjs-emscripten'
import type { Snapshot, Executable } from './contract.ts'
import type { Atom } from '../types.ts'
const vm = await getQuickJS()
export function candidates(spec: string, origin: string) {
  if (!spec.startsWith('.')) return []
  const key = path.normalize(path.join(path.dirname(origin), spec)).replace(/\.jsx?$/, '')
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
            if (e.kind !== 'entry-point' && scenario?.mocks && Object.hasOwn(scenario.mocks, e.path))
              return { namespace: 'double', path: e.path }
            if (e.kind !== 'entry-point' && scenario?.aliases && Object.hasOwn(scenario.aliases, e.path))
              return { namespace: 'memory', path: scenario.aliases[e.path] }
            const file =
              e.kind === 'entry-point'
                ? snapshot.path
                : e.path.startsWith('.')
                  ? candidates(e.path, e.importer).find((f) => Object.hasOwn(snapshot.files, f))
                  : snapshot.files['node_modules/' + e.path + '/__entry']
            if (!file) throw Error('Dependency unavailable in the isolated snapshot: ' + e.path)
            return { namespace: 'memory', path: file }
          })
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
                const marker = 'globalThis.__px_hit=true'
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
              source += '\n' + scenario.probe
            }
            used.add(e.path)
            return {
              loader: e.path.endsWith('x') ? 'tsx' : 'ts',
              contents:
                source + (e.path === snapshot.path ? '\nexport { ' + symbol + ' as __parallax };' : ''),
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
    traced: !!trace,
    probe: !!scenario,
    artifact,
    parameters,
    dependencies: [...used],
  }
}
export function replayModule(program: Executable, inputs: Atom[][]): Atom[] {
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
          `(async()=>{const values=[];for(const p of ${JSON.stringify(points)}){
 for(const index of ${JSON.stringify(program.dates ?? [])})p[index]=new Date(p[index]);
 let result;
 try{result=await parallaxGuest.__parallax(...p)}catch(e){
 if(e instanceof Error&&e.name!=='ReferenceError'&&e.message.length<=100){values.push({threw:e.name+' '+e.message});continue}
 throw e}
 function finite(x){return Number.isFinite(x)&&!Object.is(x,-0)}
 if(finite(result)||typeof result==='boolean'||typeof result==='string'&&result.length<=128||Array.isArray(result)&&result.length<=64&&result.every(finite))values.push(result)
 else throw Error("Nonportable result")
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
      const out = ctx.evalCode(
        `if(__failed||!__answer||(${!!program.traced}&&!__px_hit))throw Error("Unobserved");__answer`,
      )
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
      return values as Atom[]
    } finally {
      ctx.dispose()
    }
  }
  const output = run(inputs)
  if (JSON.stringify(output) !== JSON.stringify(run([...inputs].reverse()).reverse()))
    throw Error('Output depends on call order or runtime state.')
  return output
}
