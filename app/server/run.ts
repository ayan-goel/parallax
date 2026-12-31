import type { Plan, Outcome } from '../engine/agent/plan.ts'
import type { Packet } from '../engine/agent/packet.ts'
export const agentContext = (files: Record<string, string>, question: string) =>
  schedule<Packet>({ type: 'agent-context', files, question })
export const agentExample = (source: Snapshot, plan: Plan) =>
  schedule<Outcome>({ type: 'agent-example', source, plan })
import type { TrialInput } from '../engine/trials.ts'
import type { Behavior, Example } from '../engine/catalog.ts'
import type { Snapshot } from '../engine/adapters/contract.ts'
import type { Options } from '../engine/types.ts'
export const testPoint = (source: Snapshot, item: Behavior, input: Example['input']) =>
  schedule<Example | undefined>({ type: 'point', source, item, input })
export const inspectFile = (
  source: Snapshot,
  options?: Options,
  scenarios?: Job['scenarios'],
  requests?: TrialInput[],
) => schedule<Behavior[]>({ type: 'map', source, options, scenarios, requests })
import type { Executable, Scan, Job } from '../engine/adapters/contract.ts'
import { Worker } from 'node:worker_threads'
import type { Rule, Violation } from '../engine/rules.ts'
import type { Pair, Result } from '../engine/types.ts'
let worker: Worker | undefined
let tail = Promise.resolve()
let count = 0
export const run = (pair: Pair) => schedule<Result>({ type: 'analyze', pair })
export const scan = (snapshot: Job) => schedule<Scan>({ type: 'scan', snapshot })
export function check(source: string, rules: Rule[], runner?: Executable) {
  if (
    !Array.isArray(rules) ||
    rules.length > 128 ||
    rules.reduce((n, r) => n + r.points.length, 0) > 48000
  )
    throw Error('Rule budget exceeded.')
  return schedule<Violation[]>({ type: 'check', source, rules, runner })
}
function schedule<T>(jobData: unknown): Promise<T> {
  // Bound concurrent analysis and terminate stalled parsing independently of
  // the WASM instruction timeout. A failed worker cannot answer a later job.
  if (count >= 12) throw Error('Analyzer is busy. Try again shortly.')
  count++
  const job = tail.then(
    () =>
      new Promise<T>((resolve, reject) => {
        const w = (worker ??= new Worker(new URL('./worker.ts', import.meta.url), {
          // A worker has no GitHub credentials. Only the trusted solver needs PATH.
          env: { PATH: process.env.PATH, PARALLAX_BIN: process.env.PARALLAX_BIN ?? '' },
          resourceLimits: { maxOldGenerationSizeMb: 192 },
        }))
        const fail = () => {
          worker = undefined
          w.removeAllListeners()
          void w.terminate()
          clearTimeout(timer)
          reject(Error('Analysis exceeded a resource limit. Narrow the inputs.'))
        }
        const timer = setTimeout(fail, 18000)
        w.ref()
        w.once('error', fail)
        w.once('message', ({ data, error }) => {
          clearTimeout(timer)
          w.off('error', fail)
          w.unref()
          if (error) reject(Error(error))
          else resolve(data)
        })
        w.postMessage(jobData)
      }),
  )
  tail = job
    .then(
      () => {},
      () => {},
    )
    .finally(() => {
      count--
    })
  return job
}
