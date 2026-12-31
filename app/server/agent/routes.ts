import { createHash, randomBytes } from 'node:crypto'
import type express from 'express'
import type { Store } from '../store.ts'
import { current, createRule, saveMap } from '../catalog.ts'
import type { Behavior, Catalog } from '../../engine/catalog.ts'
import type { Plan, Outcome } from '../../engine/agent/plan.ts'
import { scenarioFor } from '../../engine/agent/replay.ts'
import { equal } from '../../engine/types.ts'
import { needsPlanner, propose, publicReader, runApproved, type Read } from './flow.ts'
import type { Planner } from './codex.ts'

export type Assistant = { planner: Planner; reader?: (name: string, map: Catalog) => Promise<Read> }
type Ticket = {
  id: string
  plan: Plan
  hash: string
  files: number
  sha: string
  version: string
  outcome?: Outcome
  revision: number
}
const hash = (value: string) => createHash('sha256').update(value).digest('hex')
const lifetime = 15 * 60_000
export function issueLink(db: Store) {
  const code = randomBytes(32).toString('hex')
  db.put('agent-link:' + hash(code), true, 60000)
  return '/api/agent/pair/' + code
}
export function paired(db: Store, id: string) {
  return db.get('agent-owner:' + id) === true
}
function checked(t: Ticket): Behavior {
  const { plan: p, outcome } = t
  if (!outcome) throw Error('Review and run the example first.')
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
type Viewer = (req: express.Request, res: express.Response) => string
export function agentRoutes(router: express.Router, db: Store, assistant: Assistant, viewer: Viewer) {
  const jobs = new Map<string, Promise<Ticket>>()
  router.get('/agent/pair/:code', (req, res) => {
    // Only the local operator can mint this one-use link. An ordinary
    // public preview session cannot run another person's subscription.
    res.set({ 'Cache-Control': 'no-store', 'Referrer-Policy': 'no-referrer' })
    if (!/^[\da-f]{64}$/.test(req.params.code) || !db.get('agent-link:' + hash(req.params.code), true))
      return res.sendStatus(403)
    db.put('agent-owner:' + viewer(req, res), true, 12 * 3600000)
    res.redirect('/#map/demo')
  })
  router.post('/map/:id/agent', async (req, res) => {
    const who = viewer(req, res),
      id = req.params.id,
      b = req.body
    const repo = db.get('recent:' + who)?.[id]
    if (!paired(db, who) || !/^public-[0-9a-f]{16}$/.test(id) || !repo)
      return res
        .status(403)
        .json({ error: 'This browser is not paired with a planner for this public project.' })
    const key = who + ':' + id
    const map = current(db, key)
    if (!map || b.sha !== map.sha || b.version !== map.updated)
      throw Error('Refresh the map to check the current revision.')
    const space = db.load(key, repo)
    const read = () => (assistant.reader ?? publicReader)(repo, map)
    function fresh() {
      if (
        !paired(db, who) ||
        current(db, key)?.updated !== b.version ||
        db.load(key, repo).version !== space.version
      )
        throw Error('The project changed. Ask again.')
    }
    const prefix = 'agent-trial:' + key + ':'
    if (b.phase === 'plan') {
      if (!needsPlanner(map, b.question))
        throw Error('Choose an unanswered question about a calculation or an approval.')
      const fingerprint = hash(JSON.stringify([map.sha, map.updated, space.version, b.question]))
      const cached = db.get(prefix + 'cache:' + fingerprint)
      let promise = jobs.get(key + fingerprint)
      if (!cached && !promise) {
        // A rerender or retry must not start a second billed turn.
        if (jobs.size) throw Error('A plan is already in progress. Try again after it finishes.')
        promise = (async () => {
          const result = await propose(map, b.question, await read(), assistant.planner)
          fresh()
          const ticket: Ticket = {
            ...result,
            id: randomBytes(18).toString('hex'),
            sha: map.sha,
            version: map.updated,
            revision: space.version,
          }
          db.put(prefix + ticket.id, ticket, lifetime)
          db.put(prefix + 'cache:' + fingerprint, ticket.id, lifetime)
          return ticket
        })().finally(() => jobs.delete(key + fingerprint))
        jobs.set(key + fingerprint, promise)
      }
      try {
        const t: Ticket = cached ? db.get(prefix + cached) : await promise!
        if (!t) throw Error('This review expired. Ask again.')
        return res.json({ phase: 'review', id: t.id, plan: t.plan, files: t.files })
      } catch (e) {
        return res.json({
          phase: 'gap',
          reason: e instanceof Error ? e.message : 'No safe call was identified.',
        })
      }
    }
    const ticket: Ticket = db.get(prefix + String(b.id))
    if (
      !ticket ||
      ticket.id !== b.id ||
      ticket.sha !== map.sha ||
      ticket.version !== map.updated ||
      ticket.revision !== space.version
    )
      throw Error('Expired or superseded review. Ask again.')
    if (b.phase === 'discard') {
      db.get(prefix + ticket.id, true)
      db.get(
        prefix +
          'cache:' +
          hash(JSON.stringify([ticket.sha, ticket.version, ticket.revision, ticket.plan.question])),
        true,
      )
      return res.json({ phase: 'discarded' })
    }
    if (
      (b.phase !== 'run' && b.phase !== 'save') ||
      (b.phase === 'run' && b.approved !== true) ||
      (b.phase === 'save' && !ticket.outcome)
    )
      throw Error('Review the exact call before running it.')
    // Use the server copy, never a submitted program, stand-in or answer.
    // Recompute again on save and prevent a discarded or stale run from
    // authorizing a decision during an asynchronous source read.
    const before = ticket.outcome
    try {
      ticket.outcome = await runApproved(ticket.plan, ticket.hash, await read())
    } catch {
      return res.json({
        phase: 'gap',
        reason:
          'The proposed call did not pass isolated replay and the output checks. No answer was saved.',
      })
    }
    fresh()
    if (!db.get(prefix + ticket.id)) throw Error('This review expired or was discarded.')
    if (b.phase === 'run') {
      db.put(prefix + ticket.id, ticket, lifetime)
      return res.json({ phase: 'tested', outcome: ticket.outcome })
    }
    if (!before || !equal(before.value, ticket.outcome.value))
      throw Error('The observed value changed. Review again.')
    const item = checked(ticket)
    if (space.rules.some((r) => r.active && r.path === item.path && r.operation === item.name))
      throw Error('A rule already watches this operation. Review it before changing the call setup.')
    createRule(
      space,
      { ...map, items: [item] },
      { index: 0, sha: map.sha, example: 0, reason: b.reason },
      'You',
      true,
    )
    // Keep assisted evidence separate from the automatic sample and any
    // formal claim. Subsequent refreshes use the stored protected fixture.
    map.assisted = [
      item,
      ...(map.assisted ?? []).filter((i) => i.path !== item.path || i.name !== item.name),
    ]
    if (JSON.stringify(map).length > 12000000) throw Error('The map reached its size limit.')
    db.db.exec('BEGIN IMMEDIATE')
    try {
      db.save(key, space)
      saveMap(db, key, map)
      db.get(prefix + ticket.id, true)
      db.db.exec('COMMIT')
    } catch (e) {
      db.db.exec('ROLLBACK')
      throw e
    }
    res.json({ phase: 'saved', rule: space.rules[0].id })
  })
}
