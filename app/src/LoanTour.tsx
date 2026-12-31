import { useEffect, useRef, useState, type FormEvent } from 'react'
import {
  ArrowRight,
  BookOpen,
  Check,
  CircleAlert,
  CheckCircle2,
  Download,
  LoaderCircle,
  RotateCcw,
  X,
} from 'lucide-react'
import { question, type Tour } from '../engine/tour.ts'
import { Difference, Edit, LoanInputs, Source, money } from './TourEvidence.tsx'
import { download, request } from './client.ts'
import './tour.css'

const steps = ['Connect', 'Ask', 'Review', 'Save', 'Check']
const stages = {
  connect: [0, 'Would the loan payment change?', 'Connect repository'],
  ask: [1, 'Ask about a payment', 'Ask'],
  review: [2, 'Review the loan terms', 'Approve and run'],
  tested: [3, 'Save the payment as a rule', 'Save rule'],
  saved: [4, 'Would rounding affect the quote?', 'Check this change'],
  changed: [4, 'Check the payment.', 'Undo and recheck'],
  restored: [4, 'Check the payment.', 'Check the change again'],
} as const

export function LoanTour({ id }: { id?: string }) {
  const [run, set] = useState<Tour>()
  const [entry, write] = useState(question)
  const [reason, explain] = useState('Keep the monthly payment consistent with the original quote.')
  const [error, fail] = useState('')
  const [pending, lock] = useState(false)
  const [editing, edit] = useState(false)
  const heading = useRef<HTMLHeadingElement>(null)
  const stage = editing ? 'ask' : (run?.stage ?? 'connect')
  const [index, title, action] = stages[stage]
  const plan = run && 'plan' in run ? run.plan : undefined
  const space = run && 'space' in run ? run.space : undefined
  const result = run && 'check' in run ? run : undefined
  const route = 'tour/' + id
  useEffect(() => {
    document.title = 'Loan demo · Parallax'
    if (!id) return
    if (!/^[a-f0-9-]{36}$/.test(id)) {
      fail('Choose a new walkthrough.')
      return
    }
    request<Tour>(route)
      .then((data) => {
        set(data)
        if ('plan' in data) write(data.plan.question)
      })
      .catch((e) => fail(e.message))
  }, [id])
  useEffect(() => {
    if (run) {
      heading.current?.focus({ preventScroll: true })
      window.scrollTo(0, 0)
    }
  }, [run, editing])

  async function advance(e: FormEvent) {
    e.preventDefault()
    if (pending) return
    fail('')
    lock(true)
    try {
      if (!id) {
        const start = location.hash
        const next = await request<Tour>('tour', {})
        if (location.hash !== start) return
        location.hash = 'tour/' + next.id
      } else if (run) {
        const body =
          stage === 'ask'
            ? { action: 'ask', question: entry }
            : stage === 'review'
              ? { action: 'run', approved: true }
              : stage === 'tested'
                ? { action: 'save', reason }
                : { action: stage === 'changed' ? 'restore' : 'change' }
        const next = await request<Tour>(route, { ...body, version: run.version })
        set(next)
        edit(false)
      }
    } catch (e) {
      fail((e as Error).message)
    } finally {
      lock(false)
    }
  }
  const status = result?.check.failed
    ? 'Rule broken'
    : result
      ? 'Rule matched'
      : stage === 'saved'
        ? 'Rule saved'
        : stage === 'tested'
          ? 'Tested · one example'
          : null
  return (
    <>
      <header className="top">
        <div className="topInner tourTop">
          <a className="brand" href="#map">
            <img src="/icon.svg" alt="" />
            Parallax
          </a>
          <span>Guided demo</span>
          <a href="#map">
            Exit demo <X />
          </a>
        </div>
      </header>
      <main className="tour">
        <ol aria-label="Demo progress">
          {steps.map((s, i) => (
            <li
              key={s}
              aria-current={index === i ? 'step' : undefined}
              className={index > i ? 'done' : ''}
            >
              <span>{index > i ? <Check /> : i + 1}</span>
              {s}
            </li>
          ))}
        </ol>
        {id && !run ? (
          <div className="empty" role="status">
            <h1>{error ? 'Couldn’t open this demo' : 'Opening your example…'}</h1>
            {error && <p>{error}</p>}
            {error && (
              <a className="link" href="#tour">
                Start a new demo
              </a>
            )}
          </div>
        ) : (
          <form className="tourSheet" onSubmit={advance}>
            <div className="tourLabel">
              {status ? (
                <span className={result?.check.failed ? 'broken' : 'tested'}>
                  {result?.check.failed ? <CircleAlert /> : <CheckCircle2 />}
                  {status}
                </span>
              ) : (
                <span>
                  Step {index + 1} of {steps.length}
                </span>
              )}
              {run && <Source />}
            </div>
            <h1 ref={heading} tabIndex={-1}>
              {result
                ? result.check.failed
                  ? 'The payment changed'
                  : stage === 'restored'
                    ? 'The original payment is back'
                    : 'The payment stayed the same'
                : title}
            </h1>
            {stage === 'connect' && (
              <>
                <p>
                  Get a quote from a public loan calculator. Save it as a rule, then test a one-line edit
                  to see if the quote holds.
                </p>
                <div className="tourRepo">
                  <Source />
                  <p>Parallax reads one file at this revision. The edit stays in a temporary copy.</p>
                </div>
              </>
            )}
            {stage === 'ask' && (
              <>
                <p>
                  Use this question or change the amount, annual rate or number of years. The calculator
                  uses Indian rupees.
                </p>
                <label>
                  Question
                  <textarea
                    rows={2}
                    maxLength={180}
                    required
                    value={entry}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
                        e.preventDefault()
                        if (entry.trim()) e.currentTarget.form?.requestSubmit()
                      }
                    }}
                    disabled={pending}
                    onChange={(e) => {
                      write(e.target.value)
                      fail('')
                    }}
                  />
                </label>
                {entry !== question && (
                  <button
                    type="button"
                    className="link"
                    disabled={pending}
                    onClick={() => {
                      write(question)
                      fail('')
                    }}
                  >
                    Use the sample question
                  </button>
                )}
              </>
            )}
            {stage === 'review' && plan && <LoanInputs plan={plan} />}
            {stage === 'tested' && run && 'outcome' in run && (
              <>
                <div className="tourAnswer">
                  <b>{money.format(run.outcome.value)}</b> per month
                </div>
                <p>{run.plan.question}</p>
                <p>
                  This rule checks one loan. It will compare the exact payment of{' '}
                  <code>{run.outcome.value}</code> rupees, before rounding for display.
                </p>
                <label>
                  Why should this stay the same?
                  <textarea
                    required
                    maxLength={320}
                    rows={2}
                    value={reason}
                    disabled={pending}
                    onChange={(e) => explain(e.target.value)}
                  />
                </label>
              </>
            )}
            {stage === 'saved' && plan && (
              <>
                <p>
                  Imagine a developer rounds the monthly rate to two decimal places. For this loan, that
                  means using{' '}
                  <strong>{(Number(plan.state.interestRate) / 12).toFixed(2)}% per month</strong>. Try
                  the edit in a temporary copy.
                </p>
                <Edit />
              </>
            )}
            {result && <Difference run={result} />}
            {space && run && 'outcome' in run && (
              <section className="tourRule" aria-label="Saved rule">
                <BookOpen />
                <div>
                  <b>{money.format(run.outcome.value)} per month</b>
                  <p>{run.plan.question}</p>
                  <p>{space.rules[0].reason}</p>
                  <button className="link" type="button" onClick={() => download(space)}>
                    <Download />
                    Export saved rule
                  </button>
                </div>
              </section>
            )}
            {error && (
              <p role="alert" className="error">
                {error}
              </p>
            )}
            <div className="tourActions">
              <button
                className="primary"
                type="submit"
                disabled={
                  pending || (stage === 'tested' && !reason.trim()) || (stage === 'ask' && !entry.trim())
                }
              >
                {pending ? (
                  <>
                    <LoaderCircle className="spin" /> {id ? 'Checking…' : 'Connecting…'}
                  </>
                ) : (
                  <>
                    {action}
                    {stage === 'changed' ? <RotateCcw /> : <ArrowRight />}
                  </>
                )}
              </button>
              {(stage === 'review' || stage === 'tested') && (
                <button
                  type="button"
                  className="link"
                  disabled={pending}
                  onClick={() => {
                    edit(true)
                    fail('')
                  }}
                >
                  Edit question
                </button>
              )}
              {space && (
                <a className="link" href="#tour">
                  New demo
                </a>
              )}
              {!id && <span>About 90 seconds · No sign-in</span>}
            </div>
          </form>
        )}
        <div className="tourFoot">
          Prepared demo ·{' '}
          {run
            ? 'Saved in this session for up to 12 hours. GitHub stays unchanged.'
            : 'No AI pairing or GitHub installation needed.'}
        </div>
      </main>
    </>
  )
}
