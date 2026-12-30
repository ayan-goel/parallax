// Reuse the frozen development list. This command never downloads sources
// or opens the held-out list and never executes application code on Node.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { createHash } from 'node:crypto'
import { analyze } from '../engine/analyze.ts'
import type { Options } from '../engine/types.ts'
const read = (file: string) => JSON.parse(readFileSync('../benchmarks/rulebook/' + file, 'utf8'))
const cases = read('cases.json')
const root = process.argv[2]
if (!root) throw Error('Pass the pinned source directory from the reproduction guide.')
const casesOut = cases.map(
  (r: { repo: string; pr: number; path: string; base: string; head: string }) => {
    const [a, b] = [r.base, r.head].map((id) => readFileSync(join(root, id, r.path), 'utf8'))
    const digests = [a, b].map((s) => createHash('sha256').update(s).digest('hex'))
    const options: Options =
      r.pr === 79
        ? { domains: { value: { values: [1.2345] }, precision: { values: [1, 2, 3, 3.1] } } }
        : r.pr === 218
          ? { domains: { itemsCount: { min: -2, max: 3 } } }
          : {}
    try {
      const result = analyze(a, b, options)
      return {
        repo: r.repo,
        pr: r.pr,
        digests,
        domains: result.domains,
        checked: result.checked,
        changed: result.changed,
        cards: result.changes.map((c) => c.examples[0]),
      }
    } catch (e) {
      return { repo: r.repo, pr: r.pr, digests, gap: (e as Error).message }
    }
  },
)
console.log(JSON.stringify(casesOut, null, 2))
