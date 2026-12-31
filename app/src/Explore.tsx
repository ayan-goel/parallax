import { useState } from 'react'
import { ArrowRight } from 'lucide-react'
import type { Behavior, Example } from '../engine/catalog.ts'
import { display, equal, type Atom } from '../engine/types.ts'

// Use actual returned observations. Never interpolate missing rows or
// silently snap a user's requested boundary to a nearby example.
export function Explore({ item, protect }: { item: Behavior; protect: (point: Example) => void }) {
  const [values, select] = useState(item.facts.at(-1)?.example.input ?? item.examples[0].input)
  const row = item.examples.find((x) => Object.entries(values).every(([k, v]) => equal(x.input[k], v)))
  function change(key: string, v: Atom) {
    select({ ...values, [key]: v })
  }
  return (
    <div className="explore">
      <b>Try a recorded input</b>
      <div className="parameters">
        {Object.entries(item.domains).map(([key, d]) => (
          <label key={key}>
            {key}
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
        <div className="reading">
          <span>
            Result <b>{display(row.value, item.unit)}</b>
          </span>
          <button className="link" onClick={() => protect(row)}>
            Set an expectation <ArrowRight />
          </button>
        </div>
      ) : (
        <p>No recorded example at this input. Try a different combination.</p>
      )}
    </div>
  )
}
