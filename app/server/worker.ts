import { parentPort } from 'node:worker_threads'
import { analyze } from '../engine/analyze.ts'
import { enforce } from '../engine/enforce.ts'
import { typescript } from '../engine/adapters/typescript.ts'
import { proveEqual } from '../engine/adapters/proof.ts'
parentPort!.on('message', async ({ type, pair, source, rules, snapshot, runner }) => {
  try {
    if (type === 'scan') return parentPort!.postMessage({ data: await typescript.scan(snapshot) })
    if (type === 'check') return parentPort!.postMessage({ data: enforce(source, rules, runner) })
    const r = analyze(pair.before, pair.after, pair.options)
    await proveEqual(pair.before, pair.after, r)
    parentPort!.postMessage({ data: r })
  } catch (e) {
    parentPort!.postMessage({ error: e instanceof Error ? e.message : 'Unsupported function' })
  }
})
