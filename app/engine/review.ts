import type { Comparison, Finding } from './adapters/contract.ts'
import { assertions, conflict, selection, type Rule, type Decision, type Violation } from './rules.ts'
export type FileReview = Comparison
export interface Review {
  number: number
  title: string
  author: string
  head: string
  base: string
  state: 'open' | 'closed' | 'merged'
  files: FileReview[]
  findings?: Finding[]
  sources?: Record<string, string>
  gaps: string[]
  decisions: Record<string, string>
  violations: Violation[]
  updated: string
}
export interface Event {
  at: string
  actor: string
  action: string
  detail: string
  head: string
  number: number
  rule?: string
}
export interface Space {
  name: string
  version: number
  rules: Rule[]
  reviews: Review[]
  events: Event[]
}
export type Status =
  | 'Changes requested'
  | 'Incomplete'
  | 'Needs review'
  | 'Samples reviewed'
  | 'Checks passed'
  | 'Merged'
  | 'Closed'
export const status = (pr: Review): Status => {
  if (pr.state !== 'open') return pr.state === 'merged' ? 'Merged' : 'Closed'
  if (pr.violations.some((v) => v.failed) || Object.values(pr.decisions).includes('Bug'))
    return 'Changes requested'
  if (
    pr.gaps.length ||
    pr.findings?.some((f) => f.tier === 'unchecked') ||
    !pr.files.length ||
    pr.files.some((f) => !f.result.exhaustive) ||
    pr.violations.some((v) => v.gap)
  )
    return 'Incomplete'
  if (pr.files.some((file, i) => file.result.changes.some((_, j) => !pr.decisions[i + '.' + j])))
    return 'Needs review'
  // Completing review of generated inputs must not turn their synthetic
  // domain into an assertion that the full operation has been covered.
  if (pr.files.some((f) => f.result.sampled && !f.result.proof)) return 'Samples reviewed'
  return 'Checks passed'
}
export function record(
  space: Space,
  review: Review,
  actor: string,
  action: string,
  detail: string,
  rule?: string,
) {
  space.events.unshift({
    at: new Date().toISOString(),
    actor,
    action,
    detail,
    number: review.number,
    head: review.head,
    rule,
  })
}
export type Vote = {
  file: number
  index: number
  single?: number
  decision: Decision
  reason: string
  number: number
  head: string
}
export function decide(space: Space, vote: Vote, actor: string, id: string) {
  const pr = space.reviews.find((p) => p.number === vote.number)
  if (!pr || pr.state !== 'open' || pr.head !== vote.head)
    throw Error('The pull request has changed. Refresh to review the latest version.')
  if (pr.author.toLowerCase() === actor.toLowerCase())
    throw Error('A different maintainer must review the author’s change.')
  if (
    !Number.isInteger(vote.file) ||
    !Number.isInteger(vote.index) ||
    (vote.single !== undefined && !Number.isInteger(vote.single))
  )
    throw Error('Invalid change.')
  const f = pr.files[vote.file]
  if (
    !f ||
    !['Intended', 'Bug'].includes(vote.decision) ||
    typeof vote.reason !== 'string' ||
    !vote.reason.trim() ||
    vote.reason.length > 320
  )
    throw Error('Choose a change and explain your decision.')
  const key = vote.file + '.' + vote.index
  if (pr.decisions[key]) throw Error('This change has already been reviewed.')
  const { rows, scope } = selection(f.result, vote.index, vote.single)
  const decision = vote.decision
  const rule: Rule = {
    id,
    path: f.path,
    defaultExport: f.runner?.defaultExport,
    lang: f.runner?.language ?? 'typescript',
    fixture: f.runner?.fixture,
    operation: f.result.name,
    unit: f.result.unit,
    points: assertions(rows, decision),
    reason: vote.reason.trim(),
    scope,
    owner: actor,
    created: new Date().toISOString(),
    active: true,
    decision,
    source: pr.head,
    pr: pr.number,
  }
  // A Bug protects the baseline immediately. An intended change must still
  // land at the reviewed revision before it can govern other pull requests.
  const intended = decision === 'Intended'
  const previous = conflict(space.rules, rule)
  if (previous) throw Error('Conflicts with “' + previous.reason + '”. Review the existing rule first.')
  if (
    space.rules
      .filter((r) => r.active || r.pending)
      .reduce((sum, r) => sum + r.points.length, rows.length) > 48000
  )
    throw Error('Rule budget reached. Review existing rules first.')
  rule.active = !intended
  rule.pending = intended
  space.rules.unshift(rule)
  if (vote.single === undefined) pr.decisions[key] = decision
  else {
    const changes = f.result.changes,
      group = changes[vote.index]
    const left = group.rows.filter((_, i) => i !== vote.single)
    // Splitting retains the index of every other decision. Remainder claims
    // name only the rows that are still available for review.
    if (left.length) {
      const example = rows[0],
        newIndex = changes.length
      changes.push({ ...group, rows, examples: rows, count: 1, when: scope })
      pr.decisions[vote.file + '.' + newIndex] = decision
      changes[vote.index] = {
        ...group,
        rows: left,
        examples: left.slice(0, 3),
        count: left.length,
        when: left.length + ' remaining combinations',
      }
    } else pr.decisions[key] = decision
  }
  record(space, pr, actor, decision, rule.reason, rule.id)
  return pr
}
export function revokePending(space: Space, pr: Review, actor: string) {
  for (const r of space.rules)
    if (r.pr === pr.number && r.pending) {
      r.pending = false
      record(space, pr, actor, 'Superseded', r.reason, r.id)
    }
}
export function closeReview(space: Space, pr: Review, merged: boolean, actor: string) {
  if (pr.state !== 'open') return
  if (merged && ['Checks passed', 'Samples reviewed'].includes(status(pr))) {
    const pending = space.rules.filter((r) => r.pr === pr.number && r.source === pr.head && r.pending)
    for (const rule of pending) {
      if (conflict(space.rules, rule))
        throw Error('A rule changed during review. Refresh this comparison.')
      rule.pending = false
      rule.active = true
      record(space, pr, actor, 'Activated', rule.reason, rule.id)
    }
  }
  revokePending(space, pr, actor)
  pr.state = merged ? 'merged' : 'closed'
  record(space, pr, actor, merged ? 'Merged' : 'Closed', pr.title)
}
export function retire(space: Space, id: string, actor: string, reason: string) {
  const rule = space.rules.find((r) => r.id === id && r.active)
  if (!rule || typeof reason !== 'string' || !reason.trim() || reason.length > 320)
    throw Error('Select an active rule and provide a reason.')
  const pr = space.reviews.find((p) => p.number === rule.pr)!
  rule.active = false
  if (pr) record(space, pr, actor, 'Retired', reason.trim(), id)
  else
    space.events.unshift({
      at: new Date().toISOString(),
      actor,
      action: 'Retired',
      detail: reason.trim(),
      rule: id,
      number: 0,
      head: rule.source,
    })
}
