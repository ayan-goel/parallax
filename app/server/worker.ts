import { parentPort } from 'node:worker_threads'
import { enforce } from '../engine/enforce.ts'
import { analyze } from '../engine/analyze.ts'
parentPort!.on('message', ({ type, pair, source, rules }) => {
  try {
    parentPort!.postMessage({
      data: type === 'check' ? enforce(source, rules) : analyze(pair.before, pair.after, pair.options),
    })
  } catch (e) {
    parentPort!.postMessage({ error: e instanceof Error ? e.message : 'Unsupported operation' })
  }
})
