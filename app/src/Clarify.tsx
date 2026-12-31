import { simulation, compareTitle, summaryScope } from '../engine/questions.ts'
import { useEffect, useState } from 'react'
import { ArrowRight, BookPlus, LoaderCircle } from 'lucide-react'
import { runChoice, needed, valueFor, type Choice } from '../engine/questions.ts'
import { readable, type Catalog, type Example } from '../engine/catalog.ts'
import { parseNumber } from '../engine/trials.ts'
import { display, type Atom } from '../engine/types.ts'
import { commitments } from '../engine/commitments.ts'
import { Commitments } from './Commitments.tsx'
import { RecordFields } from './RecordFields.tsx'
import { request } from './client.ts'
import type { Rule } from '../engine/rules.ts'
import type { Draft } from './Questions.tsx'
import './clarify.css'

type Props = { id: string; map: Catalog; rules: Rule[]; create: (d: Draft) => void }
export function Clarify({ plans, ...props }: Props & { plans: Choice[] }) {
  const [index, pick] = useState(plans.length === 1 ? 0 : -1)
  return (
    <div className="answer clarification">
      {index < 0 ? (
        <>
          <span className="badge warn">Not checked</span>
          <h2>Which calculation do you mean?</h2>
          <div className="answerChoices">
            {plans.map((plan, i) => (
              <button key={i} onClick={() => pick(i)}>
                <span>
                  <b>{plan.heading}</b>
                  <small>
                    {plan.item.path} · {Object.keys(plan.item.editable!).map(readable).join(', ')}
                  </small>
                </span>
                <ArrowRight />
              </button>
            ))}
          </div>
        </>
      ) : (
        <>
          {plans.length > 1 && (
            <button className="link" onClick={() => pick(-1)}>
              Choose another calculation
            </button>
          )}
          <Calculation {...props} choice={plans[index]} />
        </>
      )}
    </div>
  )
}
function inputs(point: Example['input'], choice: Choice) {
  const { item } = choice
  return Object.entries(point)
    .map(([key, value]) => {
      if (key === 'type' && typeof value === 'boolean' && item.fixture?.recipe === 'setting')
        return value ? 'Mode on' : 'Mode off'
      if (key === 'storedPercentage' && typeof value === 'number') return value + '% simulated rate'
      if (typeof value === 'number') {
        if (item.percentages?.includes(key)) return value + '% ' + readable(key)
        if (item.years?.includes(key) || /Years$|^years$/.test(key))
          return value + (value === 1 ? ' year' : ' years')
        if (item.months?.includes(key) || /Months$|^months$/.test(key))
          return value + (value === 1 ? ' month' : ' months')
      }
      return (
        readable(key) +
        ' ' +
        (typeof value === 'number' && Number.isSafeInteger(value)
          ? value.toLocaleString('en-US')
          : display(value, 'plain'))
      )
    })
    .join(' · ')
}
function Calculation({ choice, id, map, rules, create }: Props & { choice: Choice }) {
  const { item, ask } = choice
  const [draft, change] = useState<Record<string, string>>({})
  const [error, fail] = useState('')
  const [rows, show] = useState<Example[]>()
  const [submitted, choose] = useState<Record<string, Atom> | undefined>(() =>
    ask.length ? undefined : {},
  )
  const busy = submitted !== undefined && !error && !rows
  useEffect(() => {
    if (!submitted) return
    // A response belongs to this wording and this map only. A different
    // question, input or revision must invalidate the in-flight answer.
    let current = true
    runChoice(
      choice,
      (_, input) =>
        request<Example>('map/' + id + '/try', {
          index: map.items.indexOf(item),
          sha: map.sha,
          mapVersion: map.updated,
          input,
        }),
      submitted,
    )
      .then((result) => {
        if (current) show(result.rows)
      })
      .catch((e) => {
        if (current) fail(e.message)
      })
    return () => {
      current = false
    }
  }, [choice, submitted, map, id, item])
  function edit(key: string, value: string) {
    show(undefined)
    fail('')
    choose(undefined)
    change({ ...draft, [key]: value })
  }
  return (
    <>
      {ask.length > 0 && (
        <div className="needed">
          <span className="badge neutral">{choice.heading}</span>
          <h2>{ask.length === 1 ? needed(ask[0], choice) : 'Which inputs should we use?'}</h2>
          <p>{inputs(choice.input, choice)} · Use sample values only.</p>
          {item.fixture?.recipe === 'setting' && (
            <p className="answerScope">
              This calculation reads a saved setting. Enter a sample value to try it without reading your
              browser.
            </p>
          )}
          {choice.hint !== undefined && ask.some((k) => /rate|interest/i.test(k)) && (
            <p className="answerScope">
              The rate convention is unclear. Use {choice.hint} if this project takes a percentage, or{' '}
              {Number((choice.hint / 100).toFixed(8))} if it takes a fraction.
            </p>
          )}
          <form
            className="askInline"
            onSubmit={(e) => {
              e.preventDefault()
              const answer: Record<string, Atom> = {}
              for (const key of ask) {
                const type = item.editable![key]
                const value =
                  type === 'date'
                    ? draft[key]
                    : type === 'number'
                      ? parseNumber(draft[key] ?? '')
                      : type.find((v) => String(v) === draft[key])
                if (value === undefined) {
                  fail(
                    'Check ' + readable(key) + '. Choose a listed value or a decimal up to 10,000,000.',
                  )
                  return
                }
                answer[key] = value
              }
              show(undefined)
              fail('')
              choose(answer)
            }}
          >
            {ask.map((key) => {
              const kind = item.editable![key]
              return (
                <label key={key}>
                  {ask.length === 1 ? readable(key) : needed(key, choice)}
                  {kind === 'number' || kind === 'date' ? (
                    <input
                      required
                      autoComplete="off"
                      maxLength={18}
                      type={kind === 'date' ? 'date' : 'text'}
                      inputMode={kind === 'date' ? undefined : 'decimal'}
                      placeholder="Enter a number"
                      value={draft[key] ?? ''}
                      onChange={(e) => edit(key, e.target.value)}
                    />
                  ) : (
                    <select
                      required
                      value={draft[key] ?? ''}
                      onChange={(e) => edit(key, e.target.value)}
                    >
                      <option value="">Choose an option</option>
                      {kind.map((v) => (
                        <option key={String(v)} value={String(v)}>
                          {String(v)}
                        </option>
                      ))}
                    </select>
                  )}
                </label>
              )
            })}
            <button type="submit" className="primary" disabled={busy}>
              Run example <ArrowRight />
            </button>
          </form>
        </div>
      )}
      {busy && (
        <p className="running" role="status">
          <LoaderCircle className="spin" />
          Checking {choice.heading.toLowerCase()} at {map.sha.slice(0, 8)}…
        </p>
      )}
      {error && (
        <div role="alert">
          <span className="badge warn">Not checked</span>
          <p>{error}</p>
        </div>
      )}
      {rows && (
        <div role="status" className="checkedNow">
          <span className="badge neutral">Tested{simulation(item) ? ' · ' + simulation(item) : ''}</span>
          <h2>{compareTitle(choice, rows)}</h2>
          <p className="answerScope">{summaryScope(item)}</p>
          {rows.map((row) => {
            const matches = commitments(item, rules, { point: row })
            const result = valueFor(choice, row)!
            return (
              <div className="clientRun" key={JSON.stringify(row.input)}>
                <div>
                  <b>{inputs(row.input, choice)}</b>
                  {rows.length > 1 && <strong className="valueOut">{result}</strong>}
                  {choice.field ? (
                    <details>
                      <summary>
                        Exact result
                        {rows.length === 1 ? ' · ' + readable(choice.field) + ' ' + result : ''}
                      </summary>
                      <RecordFields value={row.value} />
                    </details>
                  ) : rows.length === 1 ? (
                    <small>Returned {result}</small>
                  ) : null}
                </div>
                {!matches.some((m) => !m.rule.limit) && (
                  <button
                    className="secondary"
                    aria-label={'Create rule for ' + inputs(row.input, choice)}
                    onClick={() => create({ item, trial: row })}
                  >
                    <BookPlus />
                    Create rule
                  </button>
                )}
                <Commitments matches={matches} id={id} />
              </div>
            )
          })}
          {choice.field && (
            <p className="answerScope">
              A rule keeps the exact values of every returned field shown here.
            </p>
          )}
          <details className="howChecked">
            <summary>How this was checked</summary>
            <p>
              {item.path} · {item.name} · {map.sha.slice(0, 8)}
            </p>
            {item.assumptions && <p>{item.assumptions}</p>}
            {choice.hint !== undefined && (
              <p>
                Rate and term conventions were inferred from the calculation and input names. Confirm
                these inputs before saving.
              </p>
            )}
            {rows.map((r) => (
              <code key={JSON.stringify(r.input)}>{JSON.stringify(r.input)}</code>
            ))}
          </details>
        </div>
      )}
      {!rows && (
        <small className="entrySource">
          {item.path} · {map.sha.slice(0, 8)}
        </small>
      )}
    </>
  )
}
