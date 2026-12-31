// Invoked through a disposable, credential-free container only. The VM
// creates independent JS realms, while Docker supplies the outer isolation.
import vm from 'node:vm'
import { readFileSync } from 'node:fs'
const batch = JSON.parse(readFileSync(0, 'utf8'))
function observe(bundle, step) {
  try {
    const result = vm.runInNewContext(
      bundle +
        ';globalThis.__px_hit=false;' +
        '(()=>{const value=parallaxGuest.__parallax(' +
        step +
        ');' +
        'if(typeof value==="boolean"||typeof value==="string"&&value.length<=128||Number.isFinite(value)&&!Object.is(value,-0))return JSON.stringify([globalThis.__px_hit,value])})()',
      Object.create(null),
      {
        timeout: 250,
        microtaskMode: 'afterEvaluate',
        contextCodeGeneration: { strings: false, wasm: false },
      },
    )
    if (typeof result === 'string' && result.length <= 1000) return JSON.parse(result)
  } catch {
    /* An unsupported setup yields no measured output. */
  }
  return null
}
const results = batch.map(({ plain, traced, count }) =>
  Array.from({ length: count }, (_, i) => {
    const a = observe(plain, i + 1),
      b = observe(traced, i + 1),
      repeat = observe(plain, i + 1)
    if (!a || !b || b[0] !== true || !repeat || a[1] !== b[1] || a[1] !== repeat[1]) return null
    return a[1]
  }),
)
process.stdout.write(JSON.stringify(results))
