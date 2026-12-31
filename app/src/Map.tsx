import { recordQuestion } from '../engine/record-answer.ts'
import { RecordFields } from './RecordFields.tsx'
import { MoreExamples } from './MoreExamples.tsx'
import { relation } from '../engine/bounds.ts'
import { commitments } from '../engine/commitments.ts'
import { Commitments } from './Commitments.tsx'
import { Explore } from './Explore.tsx'
import { useEffect, useState } from 'react'
import {
  ArrowUp,
  ArrowRight,
  ChevronRight,
  Plus,
  RefreshCw,
  Search,
  GitBranch,
  BookOpen,
  ShieldCheck,
  FlaskConical,
  ScanLine,
} from 'lucide-react'
import {
  ask,
  scope,
  tier,
  title,
  quoteQuestion,
  inputLabel,
  readable,
  testStep,
  originLabel,
  rankEntries,
  type Behavior,
  type Catalog,
  type Example,
} from '../engine/catalog.ts'
import { display, type Atom } from '../engine/types.ts'
import type { Space } from '../engine/review.ts'
import { request } from './client.ts'
import { Dialog } from './Dialog.tsx'
import './map.css'

function unsupportedCount(count: number) {
  return count === 1
    ? 'One input had an unsupported result.'
    : count + ' inputs had unsupported results.'
}

function Proof({ item, field }: { item: Behavior; field?: string }) {
  const fact = item.facts.find((x) => x.field === field)
  return (
    <details>
      <summary>Evidence & limits</summary>
      <p>
        {item.path} · {item.name}
      </p>
      {item.gap ? (
        <p>{item.gap}</p>
      ) : (
        <>
          <p>Test inputs · {scope(item)}</p>
          <p>
            {item.count.toLocaleString()} {item.count === 1 ? 'input ran' : 'inputs ran'} in isolated
            JavaScript. Only return values and supported errors are observed. External effects and other
            inputs remain unchecked.
          </p>
          {item.context && <p>{item.context}</p>}
          {item.proofGap && <p>{item.proofGap}</p>}
          {item.omitted?.length && (
            <details>
              <summary>Inputs with unsupported results ({item.omitted.length})</summary>
              <pre>{item.omitted.map((x) => JSON.stringify(x)).join('\n')}</pre>
            </details>
          )}
          {!!item.sharedCases?.length && (
            <p>At least one observation is shared with {item.sharedCases.join(', ')}.</p>
          )}
          {item.fixture?.steps &&
            item.examples.map((x, i) => {
              const step = testStep(item, x)
              return step ? (
                <p key={i}>
                  Case {step.step} · {step.path} · line {step.line}
                  <br />
                  <code>
                    {step.expression} → {display(x.value, item.unit)}
                  </code>
                </p>
              ) : null
            })}
          {item.fixture && (
            <details>
              <summary>Test scenario</summary>
              <pre>{JSON.stringify(item.fixture, null, 2)}</pre>
            </details>
          )}
          {fact?.proof && (
            <>
              <p>
                {scope(item, fact.field)} · {fact.proof.scope} Verified by {fact.proof.solver} with two
                replayed solver queries. This proof assumes the TypeScript translation matches the
                original function.
              </p>
              <code>{fact.proof.model}</code>
            </>
          )}
        </>
      )}
    </details>
  )
}
function Values({ item, example }: { item: Behavior; example: Example }) {
  return (
    <div className="valuesLine">
      {Object.entries(example.input).map(([k, v]) => (
        <span key={k}>
          {readable(inputLabel(item, k))} <b>{display(v, item.unit)}</b>
        </span>
      ))}
      {typeof example.value === 'object' && 'record' in example.value ? (
        <RecordFields value={example.value} />
      ) : (
        <>
          <ArrowRight />
          <span>
            Result <b>{display(example.value, item.unit)}</b>
          </span>
        </>
      )}
    </div>
  )
}
type Update = (body: Record<string, unknown>) => Promise<Space>
function editValue(value: Atom) {
  return typeof value === 'string' ? value : JSON.stringify(value)
}
function NewRule({
  item,
  map,
  id,
  close,
  update,
  field,
  start,
}: {
  item: Behavior
  map: Catalog
  id: string
  close: () => void
  update: Update
  field?: string
  start?: Example
}) {
  const [example, choose] = useState(
    Math.max(
      0,
      item.examples.findIndex((x) => JSON.stringify(x.input) === JSON.stringify(start?.input)),
    ),
  )
  const [limit, setLimit] = useState(field ?? '')
  const point = item.examples[example]
  const [expected, setExpected] = useState(editValue(point.value))
  const expectation = (key: string) =>
    key
      ? title(item.name) +
        ' must be ' +
        relation(item.facts.find((f) => f.field === key)?.direction) +
        ' ' +
        key
      : ''
  const [reason, set] = useState(expectation(field ?? ''))
  const [error, fail] = useState(''),
    [busy, wait] = useState(false)
  const local = id === 'demo' || id.startsWith('public-')
  return (
    <Dialog title={local ? 'Write a rule' : 'Propose a rule'} close={close}>
      <p>
        {item.label} · {item.path}
      </p>
      {item.fixture && (
        <p className="notice">
          This rule covers one observation in a test scenario. {item.fixture.title}
        </p>
      )}
      <form
        onSubmit={async (e) => {
          e.preventDefault()
          wait(true)
          try {
            const value = limit
              ? point.value
              : typeof point.value === 'number'
                ? Number(expected)
                : typeof point.value === 'string'
                  ? expected
                  : JSON.parse(expected)
            if (typeof value === 'number' && (!Number.isFinite(value) || Object.is(value, -0)))
              throw Error('Use a finite number without signed zero.')
            if (!limit && typeof value !== typeof point.value) throw Error('Use the same result type.')
            await update({
              action: 'create',
              index: map.items.indexOf(item),
              example,
              field: limit || undefined,
              direction: item.facts.find((f) => f.field === limit)?.direction,
              expected: !limit && typeof point.value !== 'object' ? value : undefined,
              reason,
              sha: map.sha,
              mapVersion: map.updated,
            })
            close()
            location.hash = 'rulebook/' + id
          } catch (e) {
            fail((e as Error).message)
          } finally {
            wait(false)
          }
        }}
      >
        <label>
          What should always hold?
          <select
            value={limit}
            onChange={(e) => {
              setLimit(e.target.value)
              set(expectation(e.target.value))
            }}
          >
            <option value="">Keep an exact result for one input</option>
            {item.facts.map((f) => (
              <option key={f.field} value={f.field}>
                Result must be {relation(f.direction)} {f.field}
              </option>
            ))}
          </select>
        </label>
        {limit ? (
          <div className="notice">
            Every value in this range is protected. Future checks must prove the bound again.
            <p>{scope(item, limit)}</p>
            <p>{item.facts.find((f) => f.field === limit)?.proof?.scope}</p>
          </div>
        ) : (
          <>
            <label>
              Choose a checked input
              <select
                value={example}
                onChange={(e) => {
                  const i = Number(e.target.value)
                  choose(i)
                  setExpected(editValue(item.examples[i].value))
                }}
              >
                {item.examples
                  .map((v, i) => ({ v, i }))
                  .filter(({ i }) => i === example || i < 100)
                  .map(({ v, i }) => (
                    <option key={i} value={i}>
                      {Object.entries(v.input)
                        .map(
                          ([key, x]) => readable(inputLabel(item, key)) + ' = ' + display(x, item.unit),
                        )
                        .join(', ')}
                    </option>
                  ))}
              </select>
            </label>
            {testStep(item, point) && (
              <div className="caseSource">
                <code>{testStep(item, point)?.input}</code>
                <code>{testStep(item, point)?.expression}</code>
              </div>
            )}
            <Values item={item} example={point} />
            <label>
              Required result
              {typeof point.value === 'number' && item.unit === 'usd'
                ? ' in dollars'
                : typeof point.value === 'number' && item.unit === 'cents'
                  ? ' in cents'
                  : ''}
              {typeof point.value === 'boolean' ? (
                <select value={expected} onChange={(e) => setExpected(e.target.value)}>
                  <option value="true">True</option>
                  <option value="false">False</option>
                </select>
              ) : typeof point.value === 'object' ? (
                'record' in point.value ? (
                  <small>This rule preserves every field of the recorded result above.</small>
                ) : (
                  <output>{display(point.value, item.unit)}</output>
                )
              ) : (
                <input
                  type={typeof point.value === 'number' ? 'number' : 'text'}
                  step={typeof point.value === 'number' ? 'any' : undefined}
                  maxLength={128}
                  required={typeof point.value === 'number'}
                  value={expected}
                  onChange={(e) => setExpected(e.target.value)}
                />
              )}
            </label>
            {expected !== editValue(point.value) && (
              <p className="notice">
                This proposed result differs from today’s example. Current code may already violate the
                rule.
              </p>
            )}
          </>
        )}
        <label>
          Rule in your own words
          <textarea
            value={reason}
            required
            rows={2}
            maxLength={320}
            onChange={(e) => set(e.target.value)}
            placeholder="What promise are we making?"
          />
        </label>
        <small>
          Only the selected condition above is enforced. Your wording records intent.{' '}
          {local ? 'Private to this workspace.' : 'Another maintainer must approve this revision.'}
        </small>
        {error && <p className="error">{error}</p>}
        <footer>
          <button type="button" className="secondary" onClick={close}>
            Cancel
          </button>
          <button type="submit" className="primary" disabled={!reason.trim() || busy}>
            {local ? 'Save rule' : 'Propose rule'}
          </button>
        </footer>
      </form>
    </Dialog>
  )
}
export function MapPage({
  id,
  space,
  update,
  view,
}: {
  id: string
  space: Space
  update: Update
  view: string
}) {
  const [map, setMap] = useState<Catalog>(),
    [problem, fail] = useState(''),
    [busy, lock] = useState(false)
  const [question, type] = useState(''),
    [submitted, answer] = useState('')
  const [selected, show] = useState<Behavior>(),
    [creating, create] = useState<{ item: Behavior; field?: string; start?: Example }>()
  const [find, search] = useState(''),
    [filter, choose] = useState('All')
  const [adding, connect] = useState(false),
    [url, input] = useState('')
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
      answer('')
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
  const items = rankEntries(map?.items ?? [])
  // Put the most recently checked files first within each evidence tier.
  // Preserve the canonical order in map.items for versioned rule selection.
  if (map?.extra?.length)
    items.sort(
      (a, b) =>
        Number(!!a.gap) - Number(!!b.gap) ||
        Number(map.extra!.includes(b.path)) - Number(map.extra!.includes(a.path)),
    )
  const activeCount = space.rules.filter((r) => r.active).length
  const response = submitted && ask(items, submitted)
  // Link only rules for the precise assertion. The example attached to a
  // verified limit cannot establish an independently approved upper bound.
  const matches =
    response && response.item && response.example
      ? commitments(
          response.item,
          space.rules,
          response.field
            ? { field: response.field, direction: response.direction }
            : { point: response.example },
        )
      : []
  const hasRule = matches.some((m) => (response && response.field ? !!m.rule.limit : !m.rule.limit))
  const suggestions = [
    ...new Set(
      items
        .filter((i) => !i.gap && items.filter((other) => other.name === i.name).length === 1)

        .slice(0, 3)
        .map((i) =>
          i.facts.length
            ? 'Can a ' +
              i.name +
              (i.facts.at(-1)?.direction === 'lower' ? ' fall below the ' : ' exceed the ') +
              i.facts[i.facts.length - 1].field +
              '?'
            : i.name === 'shipping' && i.unit === 'usd'
              ? 'What does shipping cost for a member at $100?'
              : (quoteQuestion(i) ??
                (recordQuestion(i) && ask(items, recordQuestion(i)!).item === i
                  ? recordQuestion(i)!
                  : 'How does ' + i.name + ' work?')),
        ),
    ),
  ]
  const visible = items.filter(
    (item) =>
      (filter === 'All' || tier(item) === filter) &&
      [item.name, item.path, item.label, item.summary]
        .join(' ')
        .toLowerCase()
        .includes(find.toLowerCase()),
  )
  const more = (map?.paths ?? []).filter(
    (p) => !map?.scanned.includes(p) && p.toLowerCase().includes(find.toLowerCase()),
  )
  return (
    <>
      <div className="maphead">
        <div>
          <h1>{view === 'ask' ? 'Ask your rulebook' : 'Behavior map'}</h1>
          <p>
            {space.name}{' '}
            {map && (
              <>
                {' '}
                · <GitBranch />
                {map.branch} · <code>{map.sha.slice(0, 8)}</code>
              </>
            )}
          </p>
        </div>
        <div className="buttons">
          <button
            className="secondary icon"
            title="Refresh map"
            aria-label="Refresh map"
            disabled={busy}
            onClick={() => void load({ refresh: true })}
          >
            <RefreshCw className={busy ? 'spin' : ''} />
          </button>
          <button className="secondary" onClick={() => connect(true)}>
            <Plus />
            Add repository
          </button>
        </div>
      </div>
      {problem && <p className="error">{problem}</p>}
      {!map ? (
        <div className="empty">
          {busy ? 'Reading the current revision…' : 'No map available. Check repository access.'}
        </div>
      ) : (
        <>
          <section className="question">
            <form
              onSubmit={(e) => {
                e.preventDefault()
                answer(question)
              }}
            >
              <Search />
              <textarea
                rows={1}
                aria-label="Ask about behavior"
                value={question}
                onKeyDown={(e) => {
                  if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
                    e.preventDefault()
                    if (question.trim()) e.currentTarget.form?.requestSubmit()
                  }
                }}
                onChange={(e) => {
                  type(e.target.value)
                  // Avoid pairing a changed amount or qualifier with the previous answer.
                  answer('')
                }}
                placeholder={suggestions[0] || 'Ask about a checked behavior'}
                maxLength={180}
              />
              <button aria-label="Ask" className="ask" type="submit" disabled={!question.trim()}>
                <ArrowUp />
              </button>
            </form>
            <div className="suggestions">
              {suggestions.map((q) => (
                <button
                  key={q}
                  onClick={() => {
                    type(q)
                    answer(q)
                  }}
                >
                  {q}
                </button>
              ))}
            </div>
            {response && (
              <div className="answer">
                <span className="badge">{response.tier}</span>
                <h2>{response.text}</h2>
                {response.choices && (
                  <div className="answerChoices">
                    {response.choices.slice(0, 12).map((item) => (
                      <button key={item.path + ':' + item.name} onClick={() => show(item)}>
                        <span>
                          {item.name} · {item.path}
                        </span>
                        <ChevronRight />
                      </button>
                    ))}
                    {response.choices.length > 12 && <p>Use Find behavior to narrow the list.</p>}
                  </div>
                )}
                {response.item && (
                  <>
                    {response.field && (
                      <p>
                        {scope(
                          response.item,
                          response.tier === 'Proven limit' ? response.field : undefined,
                        )}
                      </p>
                    )}
                    {response.item.omitted?.length && (
                      <p>{unsupportedCount(response.item.omitted.length)}</p>
                    )}
                    {response.alternatives && (
                      <div className="setupValues">
                        {response.alternatives.map((choice) => (
                          <button
                            key={choice.question}
                            onClick={() => {
                              type(choice.question)
                              answer(choice.question)
                            }}
                          >
                            <code>
                              {Object.entries(choice.row.input)
                                .map(
                                  ([k, v]) =>
                                    readable(inputLabel(response.item!, k)) +
                                    ' ' +
                                    display(v, response.item!.unit),
                                )
                                .join(' · ')}
                            </code>
                            <span>
                              <ArrowRight />
                              {choice.result}
                            </span>
                          </button>
                        ))}
                        <small>Choose a row to see the full result and keep it as a rule.</small>
                      </div>
                    )}
                    {!!response.item.fixture?.steps && (
                      <div className="setupValues">
                        <b>Recorded test examples</b>
                        {response.item.examples.map((x) => {
                          const step = testStep(response.item!, x)
                          if (!step) return null
                          return (
                            <button
                              key={step.step}
                              onClick={() => create({ item: response.item!, start: x })}
                            >
                              <code>{step.input || step.expression}</code>
                              <span>
                                <ArrowRight />
                                {display(x.value, response.item!.unit)}
                              </span>
                            </button>
                          )
                        })}
                        <small>
                          Select a row to keep that exact scenario. The output belongs to the full
                          example.
                        </small>
                      </div>
                    )}
                    {response.example && !response.item.fixture?.steps && (
                      <Values item={response.item} example={response.example} />
                    )}
                    <Proof
                      item={response.item}
                      field={response.tier === 'Proven limit' ? response.field : undefined}
                    />
                    <Commitments matches={matches} id={id} />
                    {response.example &&
                      !response.item.fixture?.steps &&
                      !response.item.gap &&
                      !hasRule && (
                        <button
                          className="link"
                          onClick={() =>
                            create({
                              item: response.item!,
                              field: response.tier === 'Proven limit' ? response.field : undefined,
                              start: response.example,
                            })
                          }
                        >
                          <BookOpen />
                          {response.field && response.tier !== 'Proven limit'
                            ? 'Protect this example only'
                            : 'Turn this into a rule'}
                        </button>
                      )}
                  </>
                )}
              </div>
            )}
          </section>
          {map.gaps.map((g) => (
            <div className="notice" key={g}>
              {g}
            </div>
          ))}
          <div className="catalogHead">
            <div>
              <h2>Current behavior</h2>
              <p>
                {map.scanned.length} of {map.paths.length} {map.paths.length === 1 ? 'file' : 'files'}{' '}
                inspected · {items.length} {items.length === 1 ? 'entry' : 'entries'} · {activeCount}{' '}
                active {activeCount === 1 ? 'rule' : 'rules'}
              </p>
            </div>
            <input
              className="search"
              aria-label="Find behavior"
              type="search"
              placeholder="Find an operation or file"
              value={find}
              onChange={(e) => search(e.target.value)}
            />
          </div>
          <MoreExamples map={map} busy={busy} run={() => void load({ batch: map.updated })} />
          <div className="filters">
            {['All', 'Proven limit', 'Tested', 'Not checked'].map((x) => (
              <button key={x} aria-pressed={filter === x} onClick={() => choose(x)}>
                {x} <span>{items.filter((i) => x === 'All' || tier(i) === x).length}</span>
              </button>
            ))}
          </div>
          <div className="operations">
            {visible.map((item) => {
              const Icon = item.gap ? ScanLine : item.facts.length ? ShieldCheck : FlaskConical
              return (
                <button key={item.path + ':' + item.name} onClick={() => show(item)}>
                  <span className="opicon">
                    <Icon />
                  </span>
                  <div>
                    <b>{item.label}</b>
                    {id !== 'demo' && (
                      <small className="entrySource">
                        {originLabel(item.path) && <strong>{originLabel(item.path)} · </strong>}
                        {map.extra?.includes(item.path) && <strong>Last batch · </strong>}
                        {item.path}
                      </small>
                    )}
                    <p>{item.summary}</p>
                    {item.fixture?.steps && (
                      <small>
                        {item.count} test {item.count === 1 ? 'case' : 'cases'} replayed
                        {!!item.sharedCases?.length ? ' · Shared evidence' : ''}
                      </small>
                    )}
                    {item.omitted?.length && (
                      <small>
                        {item.count} tested · {item.omitted.length} unchecked due to unsupported results
                      </small>
                    )}
                  </div>
                  <span className={'badge ' + (item.gap ? 'warn' : item.facts.length ? '' : 'neutral')}>
                    {tier(item)}
                  </span>
                  <ChevronRight />
                </button>
              )
            })}
          </div>
          {more.length > 0 && (
            <details className="other">
              <summary>
                {more.length} {more.length === 1 ? 'file' : 'files'} not inspected · choose a file to
                check
              </summary>
              {more.slice(0, 120).map((p) => (
                <button className="link" disabled={busy} key={p} onClick={() => void load({ path: p })}>
                  {p} <ArrowRight />
                </button>
              ))}
              {more.length > 120 && <p>Search to narrow this list.</p>}
            </details>
          )}
          {!visible.length && !more.length && (
            <p className="empty">No matching operations. Try another file or filter.</p>
          )}
          <div className="scopeNote">
            Proof applies to the named limit and displayed domain only. Tests describe examples. Files
            outside the selection remain unchecked.
          </div>
          {selected && (
            <Dialog title={selected.label} close={() => show(undefined)}>
              <span className="badge">{tier(selected)}</span>
              {id !== 'demo' && (
                <small className="entrySource">
                  {originLabel(selected.path) && <strong>{originLabel(selected.path)} · </strong>}
                  {selected.path}
                </small>
              )}
              <p>{selected.summary}</p>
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
              <Proof item={selected} field={selected.facts[0]?.field} />
              {!selected.gap && !!selected.examples.length && (
                <Explore
                  item={selected}
                  id={id}
                  rules={space.rules}
                  protect={(start) => {
                    create({ item: selected, start })
                    show(undefined)
                  }}
                />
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
      {adding && (
        <Dialog title="Add a repository" close={() => connect(false)}>
          <p>Browse the default branch of a public GitHub repository. No pull request needed.</p>
          <form
            onSubmit={async (e) => {
              e.preventDefault()
              lock(true)
              fail('')
              try {
                const data = await request<{ id: string }>('connect', { url })
                location.hash = 'map/' + data.id
                location.reload()
              } catch (e) {
                fail((e as Error).message)
              } finally {
                lock(false)
              }
            }}
          >
            <label>
              Public repository
              <input
                placeholder="owner/repository"
                value={url}
                onChange={(e) => input(e.target.value)}
                required
              />
            </label>
            {problem && <div className="error">{problem}</div>}
            <footer>
              <a className="link" href="#connect">
                Install GitHub App
              </a>
              <button className="primary" disabled={busy}>
                {busy ? 'Reading…' : 'Build map'}
                <ArrowRight />
              </button>
            </footer>
          </form>
        </Dialog>
      )}
    </>
  )
}
