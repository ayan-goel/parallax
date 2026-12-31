import { packet } from '../engine/agent/packet.ts'
import { verifyPlan } from '../engine/agent/replay.ts'
import { mapFile, replayPoint } from '../engine/adapters/catalog.ts'
import { parentPort } from 'node:worker_threads'
import { analyze } from '../engine/analyze.ts'
import { validate } from '../engine/limits.ts'
import { typescript } from '../engine/adapters/typescript.ts'
import { proveEqual } from '../engine/adapters/proof.ts'
parentPort!.on(
  'message',
  async ({
    files,
    question,
    plan,
    type,
    pair,
    source,
    rules,
    snapshot,
    runner,
    options,
    scenarios,
    requests,
    item,
    input,
  }) => {
    try {
      if (type === 'agent-context') return parentPort!.postMessage({ data: packet(files, question) })
      if (type === 'agent-example') {
        const { value, checks } = await verifyPlan(source, plan)
        return parentPort!.postMessage({ data: { value, checks } })
      }
      if (type === 'point')
        return parentPort!.postMessage({ data: await replayPoint(source, item, input) })
      if (type === 'map')
        return parentPort!.postMessage({ data: await mapFile(source, options, scenarios, requests) })
      if (type === 'scan') return parentPort!.postMessage({ data: await typescript.scan(snapshot) })
      if (type === 'check')
        return parentPort!.postMessage({ data: await validate(source, rules, runner) })
      const r = analyze(pair.before, pair.after, pair.options)
      await proveEqual(pair.before, pair.after, r)
      parentPort!.postMessage({ data: r })
    } catch (e) {
      parentPort!.postMessage({ error: e instanceof Error ? e.message : 'Unsupported function' })
    }
  },
)
