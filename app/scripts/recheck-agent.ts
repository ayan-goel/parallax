// Verify the captured requests against their original revisions without
// sending a new model request or accepting a proposal into any workspace.
import { readFileSync } from 'node:fs'
import { publicArchive } from '../server/archive.ts'
import { runApproved } from '../server/agent/flow.ts'
import type { Plan, Outcome } from '../engine/agent/plan.ts'
import { equal } from '../engine/types.ts'

const captured: {
  position: number
  repo: string
  sha: string
  question: string
  proposal?: { plan: Plan; hash: string }
  evidence?: Outcome
}[] = JSON.parse(
  readFileSync(new URL('../../benchmarks/rulebook/automatic/results.json', import.meta.url), 'utf8'),
)
const verified = []
for (const row of captured) {
  if (!row.proposal || !row.evidence) continue
  const { plan, hash } = row.proposal
  if (plan.question !== row.question) throw Error('Question mismatch.')
  const source = await publicArchive(row.repo, row.sha)
  try {
    const current = await runApproved(plan, hash, async (path) => {
      const body = source.files.get(path)
      if (!body) throw Error('Missing source')
      return body
    })
    if (!equal(current.value, row.evidence.value)) throw Error('Changed observation.')
    verified.push({ case: row.position, observed: current.value })
  } catch (error) {
    if (!(error instanceof Error) || !error.message.includes('omits a required field')) throw error
    verified.push({ case: row.position, blocked: 'Incomplete input record' })
  }
}
console.log(JSON.stringify(verified))
