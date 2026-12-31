import { changedFields } from '../engine/observations.ts'
import { BehaviorMap } from './BehaviorMap.tsx'
import { useState } from 'react'
import {
  ArrowRight,
  ChevronDown,
  ChevronUp,
  Check,
  ShieldCheck,
  AlertTriangle,
  ArrowDownRight,
  ArrowUpRight,
  ArrowRightLeft,
} from 'lucide-react'
import { display, equal, type Result, type Change, type Row, type Atom } from '../engine/types.ts'
export type PickChange = (change: Change, row?: Row) => void
function ShortInput({ input }: { input: Row['input'] }) {
  return (
    <div className="tokens">
      {Object.entries(input).map(([key, v]) => (
        <span key={key}>
          {key} <b>{display(v, 'plain')}</b>
        </span>
      ))}
    </div>
  )
}
export function Delta({ row, unit }: { row: Row; unit: string }) {
  return (
    <div className="delta">
      <s>{display(row.before, unit)}</s>
      <ArrowRight size={16} />
      <b>{display(row.after, unit)}</b>
    </div>
  )
}
function description(result: Result, c: Change) {
  return c.when[0].toUpperCase() + c.when.slice(1)
}
export function Report({
  result,
  select,
  decisions = [],
}: {
  result: Result
  select?: PickChange
  decisions?: string[]
}) {
  const [open, toggle] = useState<number | null>(null)
  const [page, go] = useState(0)
  const same = result.checked - result.changed
  return (
    <div className="results" aria-live="polite">
      <div className="resultHeading">
        <h2>
          {result.changes.length === 0 && !result.proof
            ? 'No differences observed'
            : (result.changes.length || 'No') + ' change' + (result.changes.length === 1 ? '' : 's')}
        </h2>
        <span className={'coverage ' + (result.proof ? '' : 'warn')}>
          {result.proof ? <ShieldCheck /> : <AlertTriangle />}
          {result.proof
            ? 'Proven equal · selected domain'
            : result.sampled || !result.exhaustive
              ? 'Tested · sample only'
              : 'Tested · selected inputs'}
        </span>
      </div>
      <div className="counts">
        <span>{result.checked.toLocaleString()} inputs checked</span>
        <i /> <span>{result.changed.toLocaleString()} changed</span>
        <i />
        <span>{same.toLocaleString()} unchanged</span>
      </div>
      {result.proof && (
        <details>
          <summary>Proof scope and evidence</summary>
          <p>
            {result.proof.scope} Checked by {result.proof.solver} with two freshly replayed queries. The
            proof is about the translated model only.
          </p>
          <code>{result.proof.model}</code>
        </details>
      )}
      {result.gaps.map((g) => (
        <div key={g} className="notice">
          {g}
        </div>
      ))}
      {result.omitted?.length && (
        <details>
          <summary>Unchecked inputs ({result.omitted.length})</summary>
          <p>
            These results could not be represented. They are excluded from the comparison and all saved
            examples.
          </p>
          <div className="scroll">
            {result.omitted.map((row, i) => (
              <div className="evidenceRow" key={i}>
                <code>{JSON.stringify(row.input)}</code>
                <b>{row.before && row.after ? 'Both versions' : row.before ? 'Before' : 'After'}</b>
              </div>
            ))}
          </div>
        </details>
      )}
      {!result.sampled && <BehaviorMap result={result} select={select} decisions={decisions} />}
      {result.changes.map((c, i) => {
        const active = open === i,
          row = c.rows[0],
          fields = changedFields(c.rows),
          moved = typeof row.before === 'number' && typeof row.after === 'number',
          Icon = moved ? (row.after > row.before ? ArrowUpRight : ArrowDownRight) : ArrowRightLeft
        const paged = c.rows.slice(page * 8, page * 8 + 8)
        return (
          <article className={'change ' + (active ? 'open' : '')} key={i}>
            <div className="cardRow">
              <button
                className="changeButton"
                onClick={() => {
                  toggle(active ? null : i)
                  go(0)
                }}
                aria-expanded={active}
              >
                <span className={'trend ' + (moved && row.after < row.before ? 'lower' : '')}>
                  <Icon />
                </span>
                <div className="changeMain">
                  <strong>
                    {fields
                      ? 'Changed ' +
                        (fields.keys.length === 1 ? 'field' : 'fields') +
                        ' · ' +
                        fields.keys.join(', ')
                      : description(result, c)}
                  </strong>
                  <div>
                    {c.count === 1 ? 'One input' : c.count.toLocaleString() + ' inputs'} ·{' '}
                    {fields
                      ? 'Example · ' + fields.example
                      : moved
                        ? (row.after > row.before ? 'Increases' : 'Decreases') +
                          (c.rows.every((r) => equal(r.before, row.before) && equal(r.after, row.after))
                            ? ' by ' +
                              display(Math.abs(Number(row.after) - Number(row.before)), result.unit)
                            : '')
                        : 'Result changed'}
                  </div>
                </div>
                {!fields && (
                  <div className="values">
                    {c.title.includes('→') ? <Delta row={row} unit={result.unit} /> : <b>{c.title}</b>}
                  </div>
                )}
                {active ? <ChevronUp /> : <ChevronDown />}
              </button>
              {select &&
                (decisions[i] ? (
                  <span className={'decided ' + (decisions[i] === 'Bug' ? 'red' : '')}>
                    <Check />
                    {decisions[i]}
                  </span>
                ) : (
                  <button className="secondary review" onClick={() => select(c)}>
                    Review
                    <ArrowRight />
                  </button>
                ))}
            </div>
            {active && (
              <section className="evidence">
                <div className="line">
                  <b>Replay examples</b>
                  <span>Both functions ran on the same inputs</span>
                </div>
                {paged.map((r, j) => (
                  <div className="evidenceRow" key={j}>
                    <ShortInput input={r.input} />
                    <Delta row={r} unit={result.unit} />
                    {select && !decisions[i] && c.count > 1 && (
                      <button className="link" onClick={() => select(c, r)}>
                        Review only this
                      </button>
                    )}
                  </div>
                ))}
                {c.count > 8 && (
                  <div className="pagination">
                    <button disabled={!page} onClick={() => go(page - 1)}>
                      Previous
                    </button>
                    <span>
                      {page * 8 + 1}–{page * 8 + paged.length} of {c.count}
                    </span>
                    <button disabled={page * 8 + 8 >= c.count} onClick={() => go(page + 1)}>
                      Next
                    </button>
                  </div>
                )}
              </section>
            )}
          </article>
        )
      })}
      {!result.changed && (
        <div className="empty">
          <Check />
          Both functions returned the same values for all {result.checked.toLocaleString()} checked
          inputs.
        </div>
      )}
      <div className="scopeNote">
        Only the selected inputs and return values were compared in isolated JavaScript. Other inputs and
        external effects are unchecked.
      </div>
    </div>
  )
}
