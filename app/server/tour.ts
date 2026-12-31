import { createHash, randomUUID } from 'node:crypto'
import type express from 'express'
import { requestFor } from '../engine/questions.ts'
import { validatePlan, type Plan } from '../engine/agent/plan.ts'
import { file, originalRate, roundedRate, repository, revision, type Tour } from '../engine/tour.ts'
import type { Space } from '../engine/review.ts'
import { checkedExample } from './agent/flow.ts'
import { Gateway, type AppConfig } from './github.ts'
import { createRule } from './catalog.ts'
import { agentExample, check, scan } from './run.ts'
import type { Store } from './store.ts'

const pinned = {
  digest: '30a8c8b48a6d3df3522629e7206114c37c85f57a6956b299db4a16b0e8dc2ebd',
  read: () =>
    new Gateway({} as AppConfig).source(
      { repo: repository, installation: 0, id: 'public' },
      '',
      revision,
      file,
    ),
}
const ttl = 12 * 3600000

// The walkthrough uses one reviewed, public file. No client input chooses a
// network destination or gets inserted in code. Recheck the cached bytes too.
async function source(db: Store, sample: typeof pinned) {
  const key = 'tour-source:' + sample.digest
  const cached = db.get(key)
  const text: string =
    cached ??
    (await sample.read().catch(() => {
      throw Error('Could not read the loan calculator from GitHub. Try connecting again.')
    }))
  if (
    createHash('sha256').update(text).digest('hex') !== sample.digest ||
    text.split(originalRate).length !== 2
  )
    throw Error('The calculator did not match the reviewed revision. Nothing ran.')
  if (!cached) db.put(key, text, ttl)
  return { path: file, files: { [file]: text } }
}

function prepare(question: unknown) {
  const q = typeof question === 'string' && question.length <= 180 ? question.trim() : ''
  const intent = requestFor(q)
  // Do not hide extra digits in the principal shown for approval.
  // Rounding a monthly rate below 0.005% to zero makes the original formula
  // divide by zero. Keep the guided calculation in its supported input range.
  if (
    !intent ||
    !['monthly payment', 'emi'].includes(intent.topic) ||
    intent.place ||
    intent.amount < 1 ||
    Number(intent.amount.toFixed(2)) !== intent.amount ||
    !intent.rate ||
    intent.rate < 0.1 ||
    intent.rate > 100 ||
    !intent.years ||
    intent.years > 50
  )
    throw Error(
      'Keep the sample wording. Enter 1 to 10,000,000 rupees with up to two decimal places, an annual rate of 0.1% to 100% and 1 to 50 whole years.',
    )
  return validatePlan({
    path: file,
    symbol: 'EmiCalculator.calculateEMI',
    line: 23,
    question: q,
    mode: 'slice',
    args: [],
    state: {
      loanAmount: String(intent.amount),
      interestRate: String(intent.rate),
      tenureMonths: String(intent.years * 12),
    },
    receiver: {},
    helpers: [],
    capture: 'setEmiOutput',
    field: ['emi'],
    meaning: 'Monthly loan payment in rupees (prepared demo, no live agent)',
    assumptions: [
      'The three form entries replace React state with text.',
      'A recorder captures one update instead of rendering the page.',
    ],
  })
}
async function observe(db: Store, sample: typeof pinned, plan: Plan) {
  const { value, checks } = await agentExample(await source(db, sample), plan)
  if (typeof value !== 'number' || !Number.isFinite(value))
    throw Error('No monthly payment could be checked.')
  return { value, checks }
}

async function replay(db: Store, sample: typeof pinned, space: Space, change: boolean) {
  const rule = space.rules[0]
  const fixture = rule?.fixture
  if (
    !rule?.active ||
    !fixture?.agent ||
    rule.source !== revision ||
    rule.path !== file ||
    rule.points.length !== 1
  )
    throw Error('The saved rule is unavailable. Start a new walkthrough.')
  const base = await source(db, sample)
  const head = change
    ? { path: file, files: { [file]: base.files[file].replace(originalRate, roundedRate) } }
    : base
  // The checkout checker rebuilds the protected call from the new body.
  // A missing runner or incomplete comparison is never a passing result.
  const report = await scan({ base, head, watch: [rule.operation], scenarios: [fixture] })
  const op = report.comparisons.find((c) => c.path === file && c.result.name === rule.operation)
  const [result] = op?.runner ? await check(op.after, [rule], op.runner) : []
  if (
    !result ||
    result.id !== rule.id ||
    result.gap ||
    result.checked !== 1 ||
    (result.failed && typeof result.first?.actual !== 'number')
  )
    throw Error('Could not check the saved rule against this file. No result was recorded.')
  return result
}

type Viewer = (req: express.Request, res: express.Response) => string
export function tourRoutes(router: express.Router, db: Store, viewer: Viewer, sample = pinned) {
  const prefix = (who: string) => 'tour:' + who + ':' + sample.digest + ':'
  function get(key: string): Tour {
    const run = db.get(key)
    if (!run) throw Error('This walkthrough expired or belongs to another browser. Start a new one.')
    return run
  }
  router.post('/tour', async (req, res) => {
    const who = viewer(req, res)
    await source(db, sample)
    const run: Tour = { id: randomUUID(), version: 1, stage: 'ask' }
    db.put(prefix(who) + run.id, run, ttl)
    res.json(run)
  })
  router.get('/tour/:id', (req, res) => res.json(get(prefix(viewer(req, res)) + req.params.id)))
  router.post('/tour/:id', async (req, res) => {
    const key = prefix(viewer(req, res)) + req.params.id
    const run = get(key)
    const b = req.body
    const next = { id: run.id, version: run.version + 1 }
    const fresh = () => {
      if (get(key).version !== b.version)
        throw Error('This walkthrough changed. Reload before continuing.')
    }
    fresh()
    const only = (extra?: string) =>
      Object.keys(b).every((k) => k === 'action' || k === 'version' || k === extra)
    let update: Tour
    if (b.action === 'ask' && only('question') && ['ask', 'review', 'tested'].includes(run.stage)) {
      update = { ...next, stage: 'review', plan: prepare(b.question) }
    } else if (run.stage === 'review' && b.action === 'run' && only('approved') && b.approved === true) {
      update = { ...next, stage: 'tested', plan: run.plan, outcome: await observe(db, sample, run.plan) }
    } else if (run.stage === 'tested' && b.action === 'save' && only('reason')) {
      const outcome = await observe(db, sample, run.plan)
      if (outcome.value !== run.outcome.value)
        throw Error('The payment changed. Review this example again.')
      const space: Space = { name: repository, version: 1, rules: [], reviews: [], events: [] }
      const map = {
        sha: revision,
        branch: 'Pinned example',
        paths: [file],
        scanned: [file],
        items: [checkedExample(run.plan, outcome)],
        gaps: [],
        updated: new Date().toISOString(),
      }
      createRule(space, map, { index: 0, sha: revision, example: 0, reason: b.reason }, 'You', true)
      update = { ...run, ...next, stage: 'saved', space }
    } else if (
      only() &&
      ((b.action === 'change' && (run.stage === 'saved' || run.stage === 'restored')) ||
        (b.action === 'restore' && run.stage === 'changed'))
    ) {
      const change = b.action === 'change'
      update = {
        ...run,
        ...next,
        stage: change ? 'changed' : 'restored',
        check: await replay(db, sample, run.space, change),
      }
    } else throw Error('Review this step before continuing.')
    // Store the entire private decision and step together. An older tab
    // cannot replace a new question or authorize a different example.
    fresh()
    db.put(key, update, ttl)
    res.json(update)
  })
}
