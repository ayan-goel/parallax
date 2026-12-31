import { RecordFields } from './RecordFields.tsx'
import { inputLabel, testStep } from '../engine/catalog.ts'
import { Commitments } from './Commitments.tsx'
import { commitments } from '../engine/commitments.ts'
import type { Rule } from '../engine/rules.ts'
import { useState } from 'react'
import { ArrowRight } from 'lucide-react'
import type { Behavior, Example } from '../engine/catalog.ts'
import { display, equal, type Atom } from '../engine/types.ts'

// Use actual returned observations. Never interpolate missing rows or
// silently snap a user's requested boundary to a nearby example.
export function Explore({
  item,
  initial,
  protect,
  id,
  rules,
}: {
  item: Behavior
  initial?: Example
  protect: (point: Example) => void
  id: string
  rules: Rule[]
}) {
  const [values, select] = useState(
    item.facts.at(-1)?.example.input ?? initial?.input ?? item.examples[0].input,
  )
  const row = item.examples.find((x) => Object.entries(values).every(([k, v]) => equal(x.input[k], v)))
  const step = row ? testStep(item, row) : undefined
  const matches = row ? commitments(item, rules, { point: row }) : []
  const omitted =
    !row && item.omitted?.some((input) => Object.entries(values).every(([k, v]) => equal(input[k], v)))
  function change(key: string, v: Atom) {
    select({ ...values, [key]: v })
  }
  return (
    <div className="explore">
      <b>Try a recorded input</b>
      <div className="parameters">
        {Object.entries(item.domains).map(([key, d]) => (
          <label key={key}>
            {inputLabel(item, key)}
            {'min' in d
              ? ' · ' +
                d.min +
                '–' +
                d.max +
                (item.unit === 'usd' ? ' USD' : item.unit === 'cents' ? ' cents' : '')
              : ''}
            {'values' in d ? (
              <select
                value={JSON.stringify(values[key])}
                onChange={(e) => change(key, JSON.parse(e.target.value))}
              >
                {d.values.map((v, i) => (
                  <option value={JSON.stringify(v)} key={i}>
                    {display(v, item.unit)}
                  </option>
                ))}
              </select>
            ) : (
              <input
                type="number"
                min={d.min}
                max={d.max}
                step="1"
                value={values[key] === undefined || Number.isNaN(values[key]) ? '' : Number(values[key])}
                onChange={(e) => change(key, e.target.valueAsNumber)}
              />
            )}
          </label>
        ))}
      </div>
      {row ? (
        <>
          {step && (
            <div className="caseSource">
              <small>
                {step.path} · line {step.line}
              </small>
              <code>{step.input}</code>
              {step.expression !== step.input && <code>{step.expression}</code>}
            </div>
          )}
          <div className="reading">
            {typeof row.value === 'object' && 'record' in row.value ? (
              <RecordFields value={row.value} />
            ) : (
              <span>
                Result <b>{display(row.value, item.unit)}</b>
              </span>
            )}
            {!matches.some((m) => !m.rule.limit) && (
              <button className="link" onClick={() => protect(row)}>
                Set an expectation <ArrowRight />
              </button>
            )}
          </div>
          <Commitments matches={matches} id={id} />
        </>
      ) : (
        <p>
          {omitted
            ? 'The result for this input could not be represented. No rule can be saved from it.'
            : 'No recorded example at this input. Try a different combination.'}
        </p>
      )}
    </div>
  )
}
