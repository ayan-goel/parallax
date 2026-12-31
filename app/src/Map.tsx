import { simulation } from '../engine/questions.ts'
import { ApprovalPicker } from './DecisionCases.tsx'
import { TryInputs } from './TryInputs.tsx'
import { relatedPaths } from '../engine/leads.ts'
import { suggestion } from '../engine/trials.ts'
import { useMemo, useState, useEffect } from 'react'
import {
  ArrowRight,
  MessageSquare,
  CirclePlay,
  Search,
  BookOpen,
  ChevronRight,
  Plus,
  RefreshCw,
  GitBranch,
  ShieldCheck,
  FlaskConical,
  ScanLine,
} from 'lucide-react'
import {
  originLabel,
  rankEntries,
  tier,
  scope,
  type Behavior,
  type Example,
  type Catalog,
} from '../engine/catalog.ts'
import { businessView } from '../engine/briefs.ts'
import type { Space } from '../engine/review.ts'
import { NewRule, type Update } from './Expectation.tsx'
import { Proof, unsupportedCount } from './Evidence.tsx'
import { Questions, badge } from './Questions.tsx'
import { MissingBehavior } from './Leads.tsx'
import { CaseRows } from './CaseRows.tsx'
import { Explore } from './Explore.tsx'
import { MoreExamples } from './MoreExamples.tsx'
import { Dialog } from './Dialog.tsx'
import { request } from './client.ts'
import './map.css'
import './brief.css'

export function MapPage({
  assistant,
  id,
  space,
  update,
  view,
  choosing,
}: {
  id: string
  space: Space
  update: Update
  view: string
  choosing: boolean
  assistant: boolean
}) {
  const [map, setMap] = useState<Catalog>(),
    [problem, fail] = useState(''),
    [busy, lock] = useState(false)
  const [question, type] = useState(''),
    [submitted, answer] = useState('')
  const [selected, open] = useState<Behavior>(),
    [creating, create] = useState<{ item: Behavior; field?: string; start?: Example; trial?: Example }>()
  const [trialQuery, setTrialQuery] = useState('')
  const show = (item?: Behavior, q = '') => {
    setTrialQuery(q)
    open(item)
  }
  const [find, search] = useState(''),
    [filter, choose] = useState('All')
  const [expanded, expand] = useState(false)
  async function load(body: Record<string, unknown> = {}) {
    lock(true)
    fail('')
    try {
      setMap(await request<Catalog>('map/' + id, body))
      if (body.batch) {
        search('')
        choose('All')
        type('')
      }
      create(undefined)
      expand(false)
      if (!body.path) answer('')
      show(undefined)
    } catch (e) {
      fail((e as Error).message)
    } finally {
      lock(false)
    }
  }
  useEffect(() => {
    void load()
  }, [id])
  const guide = useMemo(() => (map ? businessView(map) : undefined), [map])
  const items = useMemo(() => {
    if (!map || !guide) return []
    // Only order a copy. Saving an expectation must still use the index in
    // the exact map the server recorded, including after another file opens.
    return rankEntries(map.items).sort(
      (a, b) =>
        Number(!!a.gap) - Number(!!b.gap) ||
        (guide.byItem.get(b)?.weight ?? 0) - (guide.byItem.get(a)?.weight ?? 0) ||
        Number(!!map.extra?.includes(b.path)) - Number(!!map.extra?.includes(a.path)),
    )
  }, [map, guide])
  const activeCount = space.rules.filter((r) => r.active).length
  const inspect = (path: string) => {
    search(path)
    choose('All')
    if (view === 'ask') location.hash = 'map/' + id
    void load({ path })
  }
  const asking = view === 'ask'
  useEffect(() => {
    // Returning to Ask may restore a draft, but must never resubmit a planner request.
    if (!asking) answer('')
  }, [asking])
  const visible = items.filter(
    (item) =>
      (filter === 'All' || tier(item) === filter) &&
      [
        item.name,
        item.path,
        item.label,
        item.summary,
        guide?.byItem.get(item)?.heading,
        guide?.byItem.get(item)?.summary,
      ]
        .join(' ')
        .toLowerCase()
        .includes(find.toLowerCase()),
  )
  const more = (map?.paths ?? []).filter(
    (p) => !map?.scanned.includes(p) && p.toLowerCase().includes(find.toLowerCase()),
  )
  const highlights = !!guide?.featured.length && id !== 'demo' && !find
  const focused = !!guide?.featured.length && id !== 'demo' && filter === 'All' && !find
  const toShow =
    expanded || find
      ? visible
      : focused
        ? visible.filter((i) => guide.featured.some((c) => c.item === i)).slice(0, 4)
        : visible.slice(0, 5)
  const quiet = !!guide && !guide.cards.length && !find && filter === 'All'
  const needsLead =
    map &&
    guide &&
    !guide.featured.length &&
    !find &&
    filter === 'All' &&
    !expanded &&
    (!!guide.leads.length ||
      !!guide.approval.length ||
      relatedPaths(map, 'money').some((p) => !map.scanned.includes(p)))
  const current = selected && guide?.byItem.get(selected)
  const trying = selected && suggestion(trialQuery, selected)
  const explorer =
    selected &&
    !selected.approval &&
    !trying &&
    !selected.gap &&
    !selected.fixture?.steps &&
    !!selected.examples.length ? (
      <Explore
        item={selected}
        initial={current?.rows[0]}
        id={id}
        rules={space.rules}
        protect={(start) => {
          create({ item: selected, start })
          show(undefined)
        }}
      />
    ) : null
  return (
    <>
      <div className="maphead pageHeader">
        <div>
          <h1>{asking ? 'Ask about the code' : choosing ? 'Choose a behavior' : 'Behavior map'}</h1>
          <p>
            {asking
              ? 'Ask about a specific input or limit.'
              : choosing
                ? 'Open a result, choose an example or a proven limit, then create your rule.'
                : id === 'demo'
                  ? 'Select a checkout behavior to try an input or save a rule.'
                  : 'Choose a behavior to see its inputs, results and limits.'}
          </p>
        </div>
        <div className="buttons">
          {id !== 'demo' && (
            <button
              className="secondary icon"
              title="Refresh map"
              aria-label="Refresh map"
              disabled={busy}
              onClick={() => void load({ refresh: true })}
            >
              <RefreshCw className={busy ? 'spin' : ''} />
            </button>
          )}
          {asking ? (
            <a className="link" href={'#map/' + id}>
              Browse map <ArrowRight />
            </a>
          ) : choosing ? (
            <a className="link" href={'#rulebook/' + id}>
              Back to rulebook
            </a>
          ) : (
            <a className="primary" href={'#ask/' + id}>
              <MessageSquare />
              Ask a question
            </a>
          )}
          {!asking && !choosing && id === 'demo' && (
            <a className="link phoneDemo" href="#tour">
              <CirclePlay />
              Guided demo
            </a>
          )}
        </div>
      </div>
      {problem && (
        <p className="error" role="alert">
          {problem}{' '}
          <button className="link" disabled={busy} onClick={() => void load({ refresh: true })}>
            Retry
          </button>
        </p>
      )}
      {!map || !guide ? (
        !problem && (
          <div className="loading" role="status">
            Reading this revision…
          </div>
        )
      ) : (
        <>
          {asking ? (
            <>
              <Questions
                assistant={assistant && id.startsWith('public-')}
                {...{
                  map,
                  guide,
                  space,
                  id,
                  question,
                  type,
                  submitted,
                  answer,
                  show,
                  create,
                  busy,
                  inspect,
                }}
              />
              {map.gaps.map((g) => (
                <div key={g} className="notice">
                  {g}
                </div>
              ))}
            </>
          ) : (
            <>
              {(quiet || needsLead) && !!map.paths.length && (
                <MissingBehavior
                  map={map}
                  repo={space.name}
                  busy={busy}
                  inspect={inspect}
                  approval={guide.approval}
                />
              )}
              {map.gaps.map((g) => (
                <div key={g} className="notice">
                  {g}
                </div>
              ))}
              {(items.length > 0 || map.paths.length > 0) && (
                <>
                  <div className="catalogInfo">
                    {id !== 'demo' && (
                      <span>
                        <GitBranch />
                        {map.branch} <code>{map.sha.slice(0, 8)}</code>
                      </span>
                    )}
                    <span>
                      {map.scanned.length} of {map.paths.length} TypeScript{' '}
                      {map.paths.length === 1 ? 'file' : 'files'} inspected
                    </span>
                    <a href={'#rulebook/' + id}>
                      <BookOpen />
                      {activeCount} active {activeCount === 1 ? 'rule' : 'rules'}
                    </a>
                  </div>
                  <div className="catalogHead">
                    <div className="filters">
                      {highlights && (
                        <button
                          aria-pressed={focused && !expanded}
                          onClick={() => {
                            choose('All')
                            expand(false)
                          }}
                        >
                          Highlights
                        </button>
                      )}
                      {['All', 'Proven limit', 'Tested', 'Not checked'].map((x) => (
                        <button
                          key={x}
                          aria-pressed={filter === x && !(focused && !expanded) && !(quiet && !expanded)}
                          onClick={() => {
                            choose(x)
                            expand(true)
                          }}
                        >
                          {x} <span>{items.filter((i) => x === 'All' || tier(i) === x).length}</span>
                        </button>
                      ))}
                    </div>
                    <label className="searchField">
                      <Search />
                      <input
                        className="search"
                        aria-label="Find behavior"
                        type="search"
                        placeholder="Find behavior or file"
                        value={find}
                        onChange={(e) => search(e.target.value)}
                      />
                    </label>
                  </div>
                </>
              )}
              {quiet && !expanded && items.length > 0 ? (
                <button className="openGaps" onClick={() => expand(true)}>
                  See why {items.length} {items.length === 1 ? 'entry was' : 'entries were'} not checked{' '}
                  <ChevronRight />
                </button>
              ) : (
                <div className="operations">
                  {toShow.length > 0 && (
                    <div className="columnLabels" aria-hidden="true">
                      <span>Behavior</span>
                      <span>What the code does</span>
                      <span>Evidence</span>
                    </div>
                  )}
                  {toShow.map((item) => {
                    const card = guide.byItem.get(item)
                    const Icon = item.gap ? ScanLine : item.facts.length ? ShieldCheck : FlaskConical
                    return (
                      <button key={item.path + ':' + item.name} onClick={() => show(item)}>
                        <div className="opTitle">
                          <b>{card?.heading ?? item.label}</b>
                          <small className="entrySource">
                            {originLabel(item.path) && <strong>{originLabel(item.path)} · </strong>}
                            {map.extra?.includes(item.path) && <strong>Last batch · </strong>}
                            {item.path}
                          </small>
                        </div>
                        <div className="opSummary">
                          <p>{card?.summary ?? item.summary}</p>
                          {simulation(item) && <small className="caseKind">{simulation(item)}</small>}
                          {item.fixture?.steps && (
                            <small>
                              {item.count} test {item.count === 1 ? 'case' : 'cases'} replayed
                              {!!item.sharedCases?.length ? ' · Shared evidence' : ''}
                            </small>
                          )}
                          {item.omitted?.length && (
                            <small>
                              {item.count} tested · {item.omitted.length} unchecked due to unsupported
                              results
                            </small>
                          )}
                        </div>
                        <span
                          className={'badge ' + (item.gap ? 'warn' : item.facts.length ? '' : 'neutral')}
                        >
                          <Icon />
                          {tier(item)}
                        </span>
                        <ChevronRight />
                      </button>
                    )
                  })}
                  {visible.length > toShow.length && (
                    <button className="expandMap" onClick={() => expand(true)}>
                      Show {visible.length - toShow.length} more entries <ChevronRight />
                    </button>
                  )}
                </div>
              )}
              <MoreExamples map={map} busy={busy} run={() => void load({ batch: map.updated })} />
              {more.length > 0 && (
                <details className="other" open={!!find || undefined}>
                  <summary>
                    {more.length} {more.length === 1 ? 'file' : 'files'} not inspected · choose a file to
                    check
                  </summary>
                  {more.slice(0, 120).map((p) => (
                    <button className="link" disabled={busy} key={p} onClick={() => inspect(p)}>
                      {p} <ArrowRight />
                    </button>
                  ))}
                  {more.length > 120 && <p>Search to narrow this list.</p>}
                </details>
              )}
              {!visible.length && !more.length && (
                <div role="status" className="empty">
                  {find || filter !== 'All' ? (
                    <>
                      <h2>No matching behaviors</h2>
                      <p>Try a different file name or evidence type.</p>
                      <button
                        className="secondary"
                        onClick={() => {
                          search('')
                          choose('All')
                        }}
                      >
                        Clear search and filters
                      </button>
                    </>
                  ) : (
                    <>
                      <h2>No behaviors found</h2>
                      <p>
                        Try a repository with TypeScript functions. A type declaration alone has no code
                        to run.
                      </p>
                      <a className="secondary" href="#connect">
                        Add repository
                      </a>
                    </>
                  )}
                </div>
              )}
              {items.length > 0 && (
                <div className="scopeNote">
                  Proof covers only the stated limit and range. Tests cover the examples shown. Other
                  files remain unchecked.
                </div>
              )}
            </>
          )}
          {selected && (
            <Dialog title={current?.heading ?? selected.label} close={() => show(undefined)}>
              {!trying && <span className={badge(tier(selected))}>{tier(selected)}</span>}
              {id !== 'demo' && (
                <small className="entrySource">
                  {originLabel(selected.path) && <strong>{originLabel(selected.path)} · </strong>}
                  {selected.path}
                </small>
              )}
              {!trying && <p>{current?.summary ?? selected.summary}</p>}
              {id !== 'demo' && selected.editable && current && (
                <TryInputs
                  {...{ id, map }}
                  item={selected}
                  initial={current.rows[0]}
                  question={trialQuery}
                  rules={space.rules}
                  protect={(trial) => {
                    create({ item: selected, trial })
                    show(undefined)
                  }}
                />
              )}
              {selected.omitted?.length && (
                <p className="notice">
                  {unsupportedCount(selected.omitted.length)} See Evidence &amp; limits.
                </p>
              )}
              {selected.facts.map((f) => (
                <p key={f.field}>
                  Return value {f.direction === 'lower' ? '≥' : '≤'} {f.field} ·{' '}
                  {scope(selected, f.field)}
                </p>
              ))}
              {selected.approval && (
                <ApprovalPicker
                  item={selected}
                  id={id}
                  rules={space.rules}
                  protect={(start) => {
                    create({ item: selected, start })
                    show(undefined)
                  }}
                />
              )}
              {selected.fixture?.steps && selected.examples.length > 0 && (
                <>
                  <CaseRows
                    item={selected}
                    id={id}
                    rows={current && current.kind !== 'ordinary' ? current.rows : selected.examples}
                    rules={space.rules}
                    protect={(start) => {
                      create({ item: selected, start })
                      show(undefined)
                    }}
                  />
                  {current &&
                    current.kind !== 'ordinary' &&
                    current.rows.length !== selected.examples.length && (
                      <details>
                        <summary>Other results from this test file</summary>
                        <CaseRows
                          item={selected}
                          id={id}
                          rows={selected.examples.filter((x) => !current.rows.includes(x))}
                          rules={space.rules}
                          protect={(start) => {
                            create({ item: selected, start })
                            show(undefined)
                          }}
                        />
                      </details>
                    )}
                  <small>Each rule covers one recorded result in its original test setup.</small>
                </>
              )}
              <Proof item={selected} field={selected.facts[0]?.field} />
              {selected.editable && explorer && id !== 'demo' ? (
                <details>
                  <summary>Browse recorded inputs</summary>
                  {explorer}
                </details>
              ) : (
                explorer
              )}
              {!selected.gap && selected.facts.length > 0 && (
                <footer>
                  <button
                    className="primary"
                    onClick={() => {
                      create({ item: selected, field: selected.facts.at(-1)?.field })
                      show(undefined)
                    }}
                  >
                    <Plus />
                    Protect a limit
                  </button>
                </footer>
              )}
            </Dialog>
          )}
          {creating && (
            <NewRule {...creating} map={map} id={id} update={update} close={() => create(undefined)} />
          )}
        </>
      )}
    </>
  )
}
