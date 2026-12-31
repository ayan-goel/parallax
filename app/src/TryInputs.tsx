import { simulation } from '../engine/questions.ts'
import { useState } from 'react'
import { ArrowRight, BookPlus, LoaderCircle } from 'lucide-react'
import type { Behavior, Example, Catalog } from '../engine/catalog.ts'
import { title, readable } from '../engine/catalog.ts'
import { recordHighlight } from '../engine/highlights.ts'
import { parseNumber, suggestion } from '../engine/trials.ts'
import { commitments } from '../engine/commitments.ts'
import type { Rule } from '../engine/rules.ts'
import { request } from './client.ts'
import { Commitments } from './Commitments.tsx'
import { RecordFields } from './RecordFields.tsx'
import { shownValue } from '../engine/briefs.ts'

export function TryInputs({
  map,
  id,
  rules,
  item,
  initial,
  question = '',
  protect,
}: {
  map: Catalog
  id: string
  rules: Rule[]
  item: Behavior
  initial: Example
  question?: string
  protect: (row: Example) => void
}) {
  const fields = Object.entries(item.editable ?? {})
  const suggested = suggestion(question, item)
  const [draft, change] = useState(() =>
    Object.fromEntries(
      fields.map(([key]) => [
        key,
        suggested?.key === key ? String(suggested.value) : String(initial.input[key]),
      ]),
    ),
  )
  const [busy, wait] = useState(false),
    [error, fail] = useState(''),
    [row, show] = useState<Example>()
  function update(key: string, value: string) {
    // Never leave a previous answer or its approval action attached to a
    // changed amount, even for an incomplete decimal or a blank input.
    show(undefined)
    fail('')
    change({ ...draft, [key]: value })
  }
  const matches = row ? commitments(item, rules, { point: row }) : []
  return (
    <div className="tryInputs">
      <h3>{suggested ? 'Check this amount' : 'Try different inputs'}</h3>
      <p>
        {suggested && fields.length > 1
          ? 'I filled in the amount. Review the other values from a recorded example before running it.'
          : 'Use sample values only. This runs one calculation in isolation.'}
      </p>
      {item.assumptions && <p>{item.assumptions}</p>}
      <form
        className="exampleForm"
        onSubmit={async (e) => {
          e.preventDefault()
          if (busy) return
          show(undefined)
          fail('')
          wait(true)
          try {
            const input = Object.fromEntries(
              fields.map(([key, kind]) => {
                const value =
                  kind === 'date'
                    ? draft[key]
                    : kind === 'number'
                      ? parseNumber(draft[key])
                      : kind.find((v) => String(v) === draft[key])
                if (value === undefined)
                  throw Error(
                    'Enter ' +
                      readable(key) +
                      ' as a decimal up to 10,000,000 with at most eight decimal places.',
                  )
                return [key, value]
              }),
            )
            show(
              await request<Example>('map/' + id + '/try', {
                index: map.items.indexOf(item),
                sha: map.sha,
                mapVersion: map.updated,
                input,
              }),
            )
          } catch (e) {
            fail((e as Error).message)
          } finally {
            wait(false)
          }
        }}
      >
        {fields.map(([key, kind]) => (
          <label key={key}>
            {title(key)}
            {kind === 'number' || kind === 'date' ? (
              <input
                type={kind === 'date' ? 'date' : 'text'}
                inputMode={kind === 'date' ? undefined : 'decimal'}
                required
                maxLength={18}
                value={draft[key]}
                onChange={(e) => update(key, e.target.value)}
                disabled={busy}
              />
            ) : (
              <select disabled={busy} value={draft[key]} onChange={(e) => update(key, e.target.value)}>
                {kind.map((v) => (
                  <option key={String(v)} value={String(v)}>
                    {String(v)}
                  </option>
                ))}
              </select>
            )}
          </label>
        ))}
        <button type="submit" className="primary" disabled={busy}>
          {busy ? 'Running…' : 'Run example'}
          {busy ? <LoaderCircle className="spin" /> : <ArrowRight />}
        </button>
      </form>
      {error && (
        <p className="error" role="alert">
          Not checked. {error}
        </p>
      )}
      {row && (
        <div className="trialAnswer" role="status">
          <span className="badge neutral">Tested{simulation(item) ? ' · ' + simulation(item) : ''}</span>
          {typeof row.value === 'object' && 'record' in row.value ? (
            <>
              <p>{recordHighlight(item, row)?.summary ?? 'The calculation returned these values.'}</p>
              <details>
                <summary>Exact result</summary>
                <RecordFields value={row.value} />
              </details>
            </>
          ) : (
            <p>
              Result <b>{shownValue(item, row)}</b>
            </p>
          )}
          <small>
            {item.path} · {map.sha.slice(0, 8)} · One example
          </small>
          <Commitments matches={matches} id={id} />
          {!matches.some((m) => !m.rule.limit) && (
            <button className="link" type="button" onClick={() => protect(row)}>
              <BookPlus />
              Make a rule for this result
            </button>
          )}
        </div>
      )}
    </div>
  )
}
