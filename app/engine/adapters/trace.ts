import type { Job, Scan } from './contract.ts'
import { inventory } from './typescript.ts'
import { compileOperation, replayModule } from './module.ts'
import type { Atom } from '../types.ts'
import { declarationSlice } from './slice.ts'

// An inner callback may have no legal entry point. Report indirect coverage
// only when its original parent was replayed, both sides entered this body,
// and adding the marker preserved the entire observed sequence.
export async function traceChildren(
  job: Job,
  report: Scan,
  symbol: string,
  points: Atom[][],
  params: string[],
  old: Atom[],
  next: Atom[],
  isolated: boolean,
  dates: number[],
) {
  const children = report.findings
    .filter((f) => f.tier === 'unchecked' && f.symbol.startsWith(symbol + '.'))
    .slice(0, 6)
  for (const child of children) {
    try {
      const masks: boolean[][] = []
      for (const [side, values] of [
        [job.base, old],
        [job.head, next],
      ] as const) {
        const path = side.path
        const raw = side.files[path]
        const text = isolated ? declarationSlice(path, raw, symbol) : raw
        const target = inventory(path, text).get(child.symbol)
        if (!target) throw Error('No matching callback')
        const probe = {
          title: 'Parent invocation',
          symbol: child.symbol,
          inputs: [],
          probe: 'function observe(...args){return ' + symbol + '(...args)}',
        }
        const marked = await compileOperation(
          { path, files: isolated ? { [path]: text } : side.files },
          'observe',
          params,
          probe,
          target.body,
        )
        const mask: boolean[] = []
        masks.push(mask)
        const measured = replayModule({ ...marked, dates }, points, mask)
        if (JSON.stringify(measured) !== JSON.stringify(values)) throw Error('Observation mismatch')
      }
      const shared = masks[0].filter((v, i) => v && masks[1][i]).length
      if (!shared) continue
      child.reached = shared
      child.tier = 'tested'
      child.reason =
        'Reached through ' +
        symbol +
        ' on both revisions. Shared return comparison only, no independent assertion.'
      child.via = symbol
    } catch {
      /* The unchecked reason remains when either side cannot be traced. */
    }
  }
}
