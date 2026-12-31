import { CallDetails } from './AgentReview.tsx'
import { RecordFields } from './RecordFields.tsx'
import { health } from '../engine/health.ts'
import type { Catalog } from '../engine/catalog.ts'
import { request } from './client.ts'
import { useState, useEffect, useMemo, type ReactNode } from 'react'
import { ArrowRight, ChevronRight, Trash2 } from 'lucide-react'
import { Dialog } from './Dialog.tsx'
import { display } from '../engine/types.ts'
import { readable } from '../engine/catalog.ts'
import type { Rule } from '../engine/rules.ts'
export function Records({
  project,
  selected,
  tools,
  rules,
  retire,
  approve,
}: {
  selected?: string
  tools: ReactNode
  project: string
  rules: Rule[]
  approve: (r: Rule) => Promise<unknown>
  retire: (r: Rule) => void
}) {
  const [map, currentMap] = useState<Catalog>()
  const [mapError, setMapError] = useState(false)
  const [state, filter] = useState('All')
  const needsMap = rules.some((r) => r.active && r.source !== 'playground')
  useEffect(() => {
    let live = true
    setMapError(false)
    if (needsMap)
      request<Catalog>('map/' + project, {})
        .then((m) => {
          if (!live) return
          if (!m) setMapError(true)
          else currentMap(m)
        })
        .catch(() => {
          if (live) {
            currentMap(undefined)
            setMapError(true)
          }
        })
    return () => {
      live = false
    }
  }, [project, needsMap])
  const focus = rules.find((r) => r.id === selected && (r.active || r.pending))
  function set(rule?: Rule) {
    location.hash = 'rulebook/' + project + (rule ? '/' + rule.id : '')
  }
  const [query, search] = useState('')
  const current = rules.filter((r) => r.active || r.pending)
  const statuses = useMemo(
    () => new Map(rules.filter((r) => r.active || r.pending).map((r) => [r.id, health(map, r)])),
    [map, rules],
  )
  const visible = current
    .filter((r) => state === 'All' || statuses.get(r.id)?.status === state)
    .filter((r) =>
      [r.reason, r.operation, r.path, r.owner].join(' ').toLowerCase().includes(query.toLowerCase()),
    )
  useEffect(() => {
    if (![...statuses.values()].some((v) => v.status === state)) filter('All')
  }, [statuses, state])
  // A pending map read has no verdict. Do not briefly label a just-saved
  // example as unchecked while its matching snapshot is still in flight.
  if (needsMap && !map && !mapError)
    return (
      <div className="loading" role="status">
        Checking rules against the map…
      </div>
    )
  if (!current.length)
    return (
      <div className="zero">
        <h2>No rules yet</h2>
        <p>Open a result on the map, choose an input and save what should happen next time.</p>
        <a className="primary" href={'#map/' + project + '/new'}>
          Choose a behavior <ArrowRight />
        </a>
      </div>
    )
  return (
    <>
      <div className="ruleTools">
        <input
          className="search"
          placeholder="Search decisions, functions or reviewers"
          type="search"
          aria-label="Search rules"
          value={query}
          onChange={(e) => search(e.target.value)}
        />
        {tools}
      </div>
      {mapError && (
        <p className="error" role="alert">
          The current map could not be loaded.{' '}
          <a className="textLink" href={'#map/' + project}>
            Open the map and retry
          </a>
        </p>
      )}
      {map && (
        <p className="hint">
          {project === 'demo' ? (
            'Checked against the sample checkout.'
          ) : (
            <>
              Checked against {map.branch} at <code>{map.sha.slice(0, 8)}</code> on{' '}
              {new Date(map.updated).toLocaleString()}.{' '}
              <a className="textLink" href={'#map/' + project}>
                Open map to refresh
              </a>
            </>
          )}
        </p>
      )}
      <div className="filters">
        {['All', ...new Set([...statuses.values()].map((v) => v.status))].map((k) => (
          <button key={k} aria-pressed={k === state} onClick={() => filter(k)}>
            {k}{' '}
            <span>
              {k === 'All'
                ? current.length
                : [...statuses.values()].filter((x) => x.status === k).length}
            </span>
          </button>
        ))}
      </div>
      <div className="records">
        {visible.map((r) => (
          <button key={r.id} onClick={() => set(r)}>
            <span
              className={
                'badge ' +
                (statuses.get(r.id)?.status === 'Broken'
                  ? 'red'
                  : statuses.get(r.id)?.status === 'Proven'
                    ? ''
                    : 'neutral')
              }
            >
              {statuses.get(r.id)?.status}
            </span>
            <div>
              <b>{r.reason}</b>
              <small>
                {r.fixture?.recipe === 'form' && 'Simulated form · '}
                {r.fixture?.recipe === 'setting' && 'Simulated setting · '}
                {r.fixture?.recipe === 'schedule' && 'Totals only · '}
                {r.path} · {r.operation} ·{' '}
                {r.limit
                  ? r.limit.direction === 'lower'
                    ? 'Lower bound'
                    : 'Upper bound'
                  : r.points.length + (r.points.length === 1 ? ' input' : ' inputs')}{' '}
                · {r.owner}
              </small>
            </div>
            <ChevronRight />
          </button>
        ))}
      </div>
      {selected && !focus && (
        <p className="notice">
          This rule is no longer active here. Check History for earlier decisions.
        </p>
      )}
      {!visible.length && (
        <div className="empty" role="status">
          <h2>No matching rules</h2>
          <button
            className="secondary"
            onClick={() => {
              search('')
              filter('All')
            }}
          >
            Clear search and filters
          </button>
        </div>
      )}
      {focus && (
        <Dialog title={focus.reason} close={() => set(undefined)}>
          {statuses.has(focus.id) && (
            <div className={statuses.get(focus.id)?.status === 'Broken' ? 'error' : 'preview'}>
              {statuses.get(focus.id)?.description}
            </div>
          )}
          <p className="ruleSource">
            <code>
              {focus.path} · {focus.operation}
            </code>
          </p>
          <p>
            Recorded by {focus.owner} on {new Date(focus.created).toLocaleString()} ·{' '}
            <code>{focus.source.startsWith('sample-') ? focus.source : focus.source.slice(0, 8)}</code>
          </p>
          <p>
            {focus.limit ? (
              <>{focus.scope} · Proof required on every change</>
            ) : (
              focus.points.length +
              (focus.points.length === 1 ? ' exact expectation' : ' exact expectations')
            )}
          </p>
          <p>
            {focus.pending
              ? focus.pr
                ? 'Awaiting merge.'
                : 'Awaiting a second maintainer.'
              : focus.source === 'playground'
                ? 'Private to this browser.'
                : project.startsWith('public-') || project === 'demo'
                  ? 'Personal preview rule. GitHub is unchanged.'
                  : 'Active in this workspace.'}
          </p>
          {focus.fixture?.agent && (
            <>
              <h3>Reviewed Codex example</h3>
              <p>{focus.fixture.agent.question}</p>
              <CallDetails plan={focus.fixture.agent} />
            </>
          )}
          {focus.fixture && (
            <>
              <p>{focus.fixture.title}</p>
              <details>
                <summary>Full test setup</summary>
                <pre>{JSON.stringify(focus.fixture, null, 2)}</pre>
              </details>
            </>
          )}
          {!focus.limit && (
            <details>
              <summary>Recorded scope</summary>
              <code>{focus.scope}</code>
            </details>
          )}
          {focus.limit && (
            <p>
              Applies to{' '}
              {Object.entries(focus.limit.domains)
                .map(
                  ([name, d]) =>
                    name + ' ' + ('values' in d ? d.values.join(', ') : d.min + '–' + d.max),
                )
                .join(' · ')}
              . Example below.
            </p>
          )}
          <div className="scroll ruleAssertions">
            {focus.points.map((p, i) => (
              <div className="evidenceRow" key={i}>
                <span>
                  {focus.fixture?.steps?.some((s) => s.step === p.input.step) ? (
                    <>
                      <b>Test case {String(p.input.step)}</b>
                      <small className="entrySource">
                        {focus.fixture.steps.find((s) => s.step === p.input.step)?.path} · line{' '}
                        {focus.fixture.steps.find((s) => s.step === p.input.step)?.line}
                      </small>
                    </>
                  ) : (
                    Object.entries(p.input)
                      .map(([key, value]) => readable(key) + ' ' + display(value, focus.unit))
                      .join(' · ')
                  )}
                </span>
                {typeof p.expected === 'object' && 'record' in p.expected ? (
                  <RecordFields value={p.expected} />
                ) : (
                  <b>{display(p.expected, focus.unit)}</b>
                )}
              </div>
            ))}
          </div>
          {focus.pending && !focus.pr && (
            <button
              className="primary"
              onClick={() =>
                void approve(focus)
                  .then(() => set(undefined))
                  .catch(() => set(undefined))
              }
            >
              Approve proposal
            </button>
          )}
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
