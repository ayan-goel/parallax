import { useState } from 'react'
import { ArrowRight, BookOpen, ChevronRight, Trash2 } from 'lucide-react'
import { Dialog } from './Dialog.tsx'
import { display } from '../engine/types.ts'
import type { Rule } from '../engine/rules.ts'
export function Records({ rules, retire }: { rules: Rule[]; retire: (r: Rule) => void }) {
  const [focus, set] = useState<Rule>()
  const [query, search] = useState('')
  const current = rules.filter((r) => r.active || r.pending)
  const visible = current.filter((r) =>
    [r.reason, r.operation, r.path, r.owner].join(' ').toLowerCase().includes(query.toLowerCase()),
  )
  if (!current.length)
    return (
      <div className="zero">
        <BookOpen />
        <h2>No saved rules yet</h2>
        <p>Decide what should stay the same in your next change.</p>
        <a className="primary" href="#reviews">
          Browse reviews <ArrowRight />
        </a>
      </div>
    )
  return (
    <>
      <input
        className="search"
        placeholder="Search decisions, functions or reviewers"
        type="search"
        aria-label="Search rules"
        value={query}
        onChange={(e) => search(e.target.value)}
      />
      <div className="records">
        {visible.map((r) => (
          <button key={r.id} onClick={() => set(r)}>
            <span className={'badge ' + (r.pending ? 'warn' : r.decision === 'Bug' ? 'red' : '')}>
              {r.pending ? 'Pending' : r.decision}
            </span>
            <div>
              <b>{r.reason}</b>
              <small>
                {r.path} · {r.operation} · {r.points.length} inputs · {r.owner}
              </small>
            </div>
            <ChevronRight />
          </button>
        ))}
      </div>
      {!visible.length && <div className="empty">No matching rules</div>}
      {focus && (
        <Dialog title={focus.reason} close={() => set(undefined)}>
          <p>
            {focus.path} · {focus.operation} · {focus.owner}
          </p>
          <p>
            {focus.scope} · {focus.points.length} exact expectations
          </p>
          <p>
            {focus.pending
              ? 'Awaiting merge.'
              : focus.source === 'playground'
                ? 'Private to this browser.'
                : 'Active in this workspace.'}
          </p>
          <div className="scroll">
            {focus.points.map((p, i) => (
              <div className="evidenceRow" key={i}>
                <code>{JSON.stringify(p.input)}</code>
                <b>{display(p.expected, focus.unit)}</b>
              </div>
            ))}
          </div>
          {focus.active && (
            <footer>
              <button
                className="secondary"
                onClick={() => {
                  retire(focus)
                  set(undefined)
                }}
              >
                <Trash2 />
                Retire rule
              </button>
            </footer>
          )}
        </Dialog>
      )}
    </>
  )
}
