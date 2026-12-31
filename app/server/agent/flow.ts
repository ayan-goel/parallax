import { createHash } from 'node:crypto'
import { buildQuestion } from '../../engine/questions.ts'
import { answerQuestion } from '../../engine/briefs.ts'
import { eligiblePath, eligibleQuestion, rank } from '../../engine/agent/packet.ts'
import { scenarioFor } from '../../engine/agent/replay.ts'
import { parsePlan, type Plan, type Outcome } from '../../engine/agent/plan.ts'
import { prompt } from '../../engine/agent/prompt.ts'
import type { Behavior, Catalog } from '../../engine/catalog.ts'
import { publicArchive } from '../archive.ts'
import { snapshot } from '../snapshot.ts'
import { agentContext, agentExample } from '../run.ts'
import { Gateway, type AppConfig } from '../github.ts'
import type { Planner } from './codex.ts'

export function needsPlanner(map: Catalog, q: string) {
  return (
    eligibleQuestion(q) &&
    answerQuestion(map, q).tier === 'Not checked' &&
    buildQuestion(map, q).length === 0
  )
}
// Only public, pinned sources enter the personal planner. Never pass an
// installation credential or forward a client-specified source URL.
export async function publicReader(repo: string, map: Catalog) {
  if (!/^[\w-]+\/[\w.-]+$/.test(repo) || !/^[0-9a-f]{40}$/.test(map.sha))
    throw Error('Expected a pinned public repository.')
  if (!map.treeOnly) {
    const archive = await publicArchive(repo, map.sha)
    if (archive.sha !== map.sha) throw Error('Revision mismatch.')
    return async (path: string) => {
      const text = archive.files.get(path)
      if (!text) throw Error('Unavailable module.')
      return text
    }
  }
  const gh = new Gateway({} as AppConfig)
  return async (path: string) => gh.source({ id: 'public', repo, installation: 0 }, '', map.sha, path)
}
export type Read = (path: string) => Promise<string>
export async function propose(map: Catalog, q: string, read: Read, planner: Planner) {
  if (!needsPlanner(map, q)) throw Error('A direct check or clarification takes priority.')
  const files: Record<string, string> = Object.create(null)
  // Bound network fan-out and the parsing worker independently. Source rank
  // selects evidence to inspect and has no influence on an approved result.
  const paths = map.paths
    .filter(eligiblePath)
    .map((path) => ({ path, weight: rank(path, '', q) }))
    .sort((a, b) => b.weight - a.weight)
  let bytes = 0
  for (const { path } of paths.slice(0, map.treeOnly ? 10 : 80)) {
    if (bytes >= 1200000) break
    try {
      const text = await read(path)
      if (text.length > 120000) continue
      files[path] = text
      bytes += text.length
    } catch {
      /* Missing source cannot be cited by the agent. */
    }
  }
  const input = await agentContext(files, q)
  if (!input.targets.length)
    throw Error('No callable target was found in the selected TypeScript sources.')
  const proposed = parsePlan(await planner.propose(prompt(input, q)), input, q)
  const hash = createHash('sha256').update(files[proposed.path]).digest('hex')
  return { plan: proposed, hash, files: input.sources.length }
}
export async function runApproved(plan: Plan, hash: string, read: Read) {
  const src = await snapshot(plan.path, read)
  if (createHash('sha256').update(src.files[plan.path]).digest('hex') !== hash)
    throw Error('The reviewed source changed.')
  return agentExample(src, plan)
}

// The same verified observation must produce the same exact rule in a
// prepared walkthrough and in a live planner session. Neither earns a proof.
export function checkedExample(p: Plan, outcome: Outcome): Behavior {
  return {
    name: p.symbol,
    label: p.meaning,
    path: p.path,
    unit: 'plain',
    language: 'typescript',
    summary: 'One tested example with reviewed inputs.',
    count: 1,
    fixture: scenarioFor(p),
    facts: [],
    domains: { example: { values: [1] } },
    examples: [{ input: { example: 1 }, value: outcome.value }],
  }
}
