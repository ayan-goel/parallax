import { readable } from '../engine/catalog.ts'
import type { savedObservation } from '../engine/agent/saved.ts'
import { useEffect, useState } from 'react'
import { ArrowRight, BookPlus, LoaderCircle } from 'lucide-react'
import type { Plan, Outcome } from '../engine/agent/plan.ts'
import type { Catalog } from '../engine/catalog.ts'
import { request } from './client.ts'
import { display } from '../engine/types.ts'
import { RecordFields } from './RecordFields.tsx'
import './agent.css'

type Draft = { phase: 'review'; id: string; plan: Plan; files: number }
type Reply =
  | Draft
  | { phase: 'gap'; reason: string }
  | { phase: 'tested'; outcome: Outcome }
  | { phase: 'saved'; rule: string }
  | { phase: 'discarded' }
export function CallDetails({ plan: p }: { plan: Plan }) {
  const all = [
    ['Arguments', p.args],
    ['Simulated state', p.state],
    ['Synthetic receiver', p.receiver],
    ['Original helpers', p.helpers],
    ['Captured setter', p.capture],
    ['Selected fields', p.field],
  ] as const
  return (
    <div className="callDetails">
      <div className="callPath">
        <code>
          {p.path} · line {p.line}
        </code>
        <b>{p.symbol}</b>
      </div>
      <p>
        {p.mode === 'module'
          ? 'The named function runs inside the linked module.'
          : 'Only the selected declaration and named helpers run. Calling code, constructors and page setup are skipped.'}
      </p>
      {p.capture && <p>The setter records one update. The page does not render.</p>}
      {JSON.stringify([p.args, p.state, p.receiver]).includes('"$form"') && (
        <p>The form substitute returns the listed values when a field is requested.</p>
      )}
      {all.map(([label, value]) =>
        !value || !Object.keys(value).length ? null : (
          <div className="callInput" key={label}>
            <span>{label}</span>
            <pre tabIndex={0}>{typeof value === 'string' ? value : JSON.stringify(value, null, 2)}</pre>
          </div>
        ),
      )}
      {!p.capture && !p.field.length && <p>The entire supported return value will be checked.</p>}
    </div>
  )
}

function outputTitle(plan: Plan, value: Outcome['value']) {
  const field = plan.field.at(-1)
  const name = typeof field === 'string' ? readable(field) : 'result'
  return 'The ' + name + ' was ' + display(value, 'plain') + '.'
}
export function SavedCase({
  saved,
  id,
}: {
  saved: NonNullable<ReturnType<typeof savedObservation>>
  id: string
}) {
  const { item, rule, conflict } = saved
  const plan = rule.fixture!.agent!
  return (
    <div className="answer">
      <span className="badge neutral">Tested · saved example</span>
      <h2>{outputTitle(plan, item.examples[0].value)}</h2>
      <p>This checks the approved inputs below. Other cases remain unchecked.</p>
      <a className="link" href={'#rulebook/' + id + '/' + rule.id}>
        {conflict ? 'Different from the rule' : 'Matches your rule'} · {rule.reason}
      </a>
      <CallDetails plan={plan} />
    </div>
  )
}
export function AgentReview({ map, id, question }: { map: Catalog; id: string; question: string }) {
  const [draft, setDraft] = useState<Draft>(),
    [outcome, setOutcome] = useState<Outcome>()
  const [stage, setStage] = useState<
    'thinking' | 'review' | 'testing' | 'tested' | 'saving' | 'gap' | 'discarded'
  >('thinking')
  const [error, fail] = useState(''),
    [accepted, confirm] = useState(false),
    [intent, write] = useState('')
  const route = 'map/' + id + '/agent'
  const invoke = (fields: Record<string, unknown>) =>
    request<Reply>(route, { sha: map.sha, version: map.updated, ...fields })
  useEffect(() => {
    // The parent keys this component by exact question and snapshot.
    // A late reply cannot become a proposal for a newly selected project.
    let current = true
    invoke({ phase: 'plan', question })
      .then((r) => {
        if (!current) return
        if (r.phase !== 'review') throw Error(r.phase === 'gap' ? r.reason : 'No supported call.')
        setDraft(r)
        setStage('review')
      })
      .catch((e) => {
        if (current) {
          fail(e.message)
          setStage('gap')
        }
      })
    return () => {
      current = false
    }
  }, [map.sha, map.updated, question, id])
  async function act(phase: 'run' | 'save' | 'discard') {
    if (!draft || (phase === 'run' && !accepted)) return
    fail('')
    setStage(phase === 'save' ? 'saving' : 'testing')
    try {
      const result = await invoke({
        phase,
        id: draft.id,
        approved: phase === 'run' && accepted,
        reason: phase === 'save' ? intent : undefined,
      })
      if (result.phase === 'gap') throw Error(result.reason)
      if (result.phase === 'tested') {
        setOutcome(result.outcome)
        setStage('tested')
      } else if (result.phase === 'saved') {
        location.hash = 'rulebook/' + id + '/' + result.rule
        location.reload()
      } else if (result.phase === 'discarded') setStage('discarded')
      else throw Error('The proposal changed. Ask again.')
    } catch (e) {
      fail((e as Error).message)
      setStage(phase === 'save' ? 'tested' : 'gap')
    }
  }
  if (stage === 'discarded') return <p className="agentGap">Proposal discarded. Nothing was saved.</p>
  if (stage === 'thinking')
    return (
      <p className="agentGap" role="status">
        <LoaderCircle className="spin" />
        Codex is looking for a way to test this question…
      </p>
    )
  if (stage === 'gap' || !draft)
    return (
      <p className="agentGap" role="status">
        <b>Not checked</b> {error}
      </p>
    )
  const p = draft.plan
  return (
    <div className="agentReview">
      <div className="agentHead">
        <span className="badge neutral">
          {outcome ? 'Tested · one example' : 'Review before running'}
        </span>
        <small>Codex · {map.sha.slice(0, 8)}</small>
      </div>
      {outcome ? (
        <div className="verifiedValue" role="status">
          <h2>
            {typeof outcome.value === 'object'
              ? 'The call returned these values.'
              : outputTitle(p, outcome.value)}
          </h2>
          {typeof outcome.value === 'object' &&
            ('record' in outcome.value ? (
              <RecordFields value={outcome.value} />
            ) : (
              <pre>{display(outcome.value, 'plain')}</pre>
            ))}
          <p>
            The selected code ran in isolation. Replacing its output changed the observed result. This
            checks one example under the inputs below.
          </p>
        </div>
      ) : (
        <>
          <h2>Does this test your question?</h2>
          <p>
            Codex found a possible call after reading {draft.files}{' '}
            {draft.files === 1 ? 'file' : 'files'}. It hasn’t run yet.
          </p>
        </>
      )}
      <div className="assumptionBlock">
        <h3>Proposed interpretation · unverified</h3>
        <strong>{p.meaning}</strong>
        {p.assumptions.length > 0 && (
          <ul>
            {p.assumptions.map((condition, i) => (
              <li key={i}>{condition}</li>
            ))}
          </ul>
        )}
        <p>
          These assumptions describe a single test. The app’s defaults and recommendations have not been
          verified.
        </p>
      </div>
      <CallDetails plan={p} />
      {!outcome ? (
        <>
          <label className="agree">
            <input
              type="checkbox"
              checked={accepted}
              onChange={(e) => confirm(e.target.checked)}
              disabled={stage === 'testing'}
            />
            I approve these inputs and substitutes for this example only.
          </label>
          <div className="agentActions">
            <button
              className="primary"
              disabled={!accepted || stage === 'testing'}
              onClick={() => void act('run')}
            >
              {stage === 'testing' ? <LoaderCircle className="spin" /> : <ArrowRight />}Approve and run
            </button>
            <button className="link" disabled={stage === 'testing'} onClick={() => void act('discard')}>
              Discard
            </button>
          </div>
        </>
      ) : (
        <>
          <details className="checkReceipt">
            <summary>How we checked this</summary>
            <p>
              The worker matched the source revision, traced entry, repeated the call and checked the
              output against two temporary changes to the function. This does not verify the assumptions
              or any live workflow.
            </p>
          </details>
          <label>
            What should stay true?
            <textarea
              value={intent}
              onChange={(e) => write(e.target.value)}
              rows={2}
              maxLength={320}
              placeholder="Explain why this one result matters."
            />
          </label>
          <small>
            Save only this exact result in your personal rulebook. The check runs again before saving.
            GitHub stays unchanged.
          </small>
          {error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}
          <div className="agentActions">
            <button
              className="primary"
              disabled={stage === 'saving' || !intent.trim()}
              onClick={() => void act('save')}
            >
              <BookPlus />
              {stage === 'saving' ? 'Rechecking…' : 'Save rule'}
            </button>
          </div>
        </>
      )}
    </div>
  )
}
