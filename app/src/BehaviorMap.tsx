import { useState } from 'react'
import { display, equal, type Result, type Row } from '../engine/types.ts'
import type { PickChange } from './Report.tsx'

// Only render contiguous, fully enumerated integer axes. A densely painted
// line must never imply that sampled points fill the space between them.
export function BehaviorMap({
  result,
  select,
  decisions,
}: {
  result: Result
  select?: PickChange
  decisions: string[]
}) {
  const [picked, pick] = useState<Row>()
  if (!result.mapRows || !result.changes.length) return null
  const axis = Object.keys(result.domains).find((k) => 'min' in result.domains[k])!
  const side = Object.keys(result.domains).find((k) => k !== axis)
  const rows = result.mapRows
  const split = side ? [...new Set(rows.map((r) => r.input[side!]))] : [null]
  const current = picked ?? result.changes[0].rows[0]
  const group = result.changes.findIndex((g) =>
    g.rows.some((r) => JSON.stringify(r.input) === JSON.stringify(current.input)),
  )
  const unit = result.unit
  function label(v: Row['before'] | null) {
    if (v === null) return axis
    if (side === 'member') return v ? 'Member' : 'Non-member'
    return side + ' = ' + String(v)
  }
  return (
    <section className="map" aria-label="Behavior map">
      <div className="line">
        <b>Explore inputs</b>
        <span>
          <i /> Changed <i /> Unchanged
        </span>
      </div>
      {split.map((key) => {
        const points = rows
          .filter((r) => key === null || r.input[side!] === key)
          .sort((a, b) => Number(a.input[axis]) - Number(b.input[axis]))
        const value = points.findIndex((r) => r.input[axis] === current.input[axis])
        const highlight = key === null || current.input[side!] === key
        const spans: { diff: boolean; count: number }[] = []
        for (const r of points) {
          const diff = !equal(r.before, r.after)
          if (spans.at(-1)?.diff === diff) spans.at(-1)!.count++
          else spans.push({ diff, count: 1 })
        }
        return (
          <div className="maprow" key={String(key)}>
            <span>{label(key)}</span>
            <div className={'rail ' + (highlight ? 'selected' : '')}>
              {spans.map((s, i) => (
                <i key={i} className={s.diff ? 'diff' : ''} style={{ flex: s.count }} />
              ))}
              {highlight && <em style={{ left: ((value + 0.5) / points.length) * 100 + '%' }} />}
              <input
                type="range"
                aria-label={label(key) + ' ' + axis}
                min={0}
                max={points.length - 1}
                value={Math.max(0, value)}
                aria-valuetext={display(points[Math.max(0, value)].input[axis], unit)}
                onFocus={() => pick(points[Math.max(0, value)])}
                onChange={(e) => pick(points[e.target.valueAsNumber])}
                onPointerMove={(e) => {
                  if (e.pointerType === 'mouse') {
                    const rect = e.currentTarget.getBoundingClientRect()
                    const index = Math.floor(((e.clientX - rect.left) / rect.width) * points.length)
                    if (points[index]) pick(points[index])
                  }
                }}
              />
            </div>
          </div>
        )
      })}
      <div className="mapread">
        <span>
          {side ? label(current.input[side!]) + ' · ' : ''}
          {axis} <b>{display(current.input[axis], unit)}</b>
        </span>
        <span>
          {display(current.before, unit)} → {display(current.after, unit)}
        </span>
        {group < 0 ? (
          <span>Unchanged</span>
        ) : select && !decisions[group] ? (
          <button
            className="link"
            onClick={() => {
              const c = result.changes[group]
              select(
                c,
                c.rows.find((r) => JSON.stringify(r.input) === JSON.stringify(current.input)),
              )
            }}
          >
            Review this input
          </button>
        ) : (
          <span>{decisions[group] || 'Changed'}</span>
        )}
      </div>
    </section>
  )
}
