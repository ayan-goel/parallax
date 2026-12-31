import { useState } from 'react'
import { ArrowRight } from 'lucide-react'
import { RecordFields } from './RecordFields.tsx'
import { relation } from '../engine/bounds.ts'
import {
  scope,
  title,
  readable,
  inputLabel,
  testStep,
  type Catalog,
  type Behavior,
  type Example,
} from '../engine/catalog.ts'
import { display, type Atom } from '../engine/types.ts'
import { shownValue } from '../engine/briefs.ts'
import { caseLabel, otherConditions, ruleDraft } from '../engine/case-labels.ts'
import type { Space } from '../engine/review.ts'
import { Dialog } from './Dialog.tsx'
export function Values({ item, example }: { item: Behavior; example: Example }) {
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
export type Update = (body: Record<string, unknown>) => Promise<Space>
function editValue(value: Atom) {
  return typeof value === 'string' ? value : JSON.stringify(value)
}
export function NewRule({
  item,
  map,
  id,
  close,
  update,
  field,
  start,
  trial,
}: {
  item: Behavior
  map: Catalog
  id: string
  close: () => void
  update: Update
  field?: string
  start?: Example
  trial?: Example
}) {
  const example =
    start && !trial
      ? item.examples.findIndex((x) => JSON.stringify(x.input) === JSON.stringify(start.input))
      : 0
  // A displayed result must fail closed if the underlying row disappears.
  // Never fall back to the first row when saving a filtered or sorted view.
  const [limit, setLimit] = useState(field ?? '')
  const point = trial ?? item.examples[example] ?? start!
  const [expected, setExpected] = useState(editValue(point.value))
  const expectation = (key: string) =>
    key
      ? title(item.name) +
        ' must be ' +
        relation(item.facts.find((f) => f.field === key)?.direction) +
        ' ' +
        key
      : ''
  const [custom, set] = useState<string>()
  const result =
    typeof point.value === 'number' && Number.isFinite(Number(expected))
      ? Number(expected)
      : typeof point.value === 'boolean'
        ? expected === 'true'
        : typeof point.value === 'string'
          ? expected
          : point.value
  const reason = custom ?? (limit ? expectation(limit) : ruleDraft(item, point, result))
  const [error, fail] = useState(''),
    [busy, wait] = useState(false)
  const local = id === 'demo' || id.startsWith('public-')
  return (
    <Dialog title={local ? 'Create rule' : 'Propose a rule'} close={close}>
      <p className="ruleSource">
        <code>{item.path}</code> · {item.name}
      </p>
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
              trial,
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
        {!trial && !!item.facts.length && (
          <label>
            What should always hold?
            <select
              value={limit}
              onChange={(e) => {
                setLimit(e.target.value)
                set(undefined)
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
        )}
        {limit ? (
          <div className="notice">
            The rule applies to every value in this range. Future checks must prove the bound again.
            <p>{scope(item, limit)}</p>
            <p>{item.facts.find((f) => f.field === limit)?.proof?.scope}</p>
          </div>
        ) : (
          <>
            <div className="rulePoint">
              <small>{item.fixture ? 'Only this recorded scenario' : 'Only this input'}</small>
              <b>{caseLabel(item, point).input}</b>
              {otherConditions(item, point) && <p>{otherConditions(item, point)}</p>}
              {testStep(item, point) && (
                <details>
                  <summary>
                    Case {point.input.step.toString()} · {testStep(item, point)?.path} · line{' '}
                    {testStep(item, point)?.line}
                  </summary>
                  <code>{testStep(item, point)?.input}</code>
                  <br />
                  <code>{testStep(item, point)?.expression}</code>
                </details>
              )}
              {!point.context && item.fixture && <p>{item.fixture.title}</p>}
              {typeof point.value === 'object' && 'record' in point.value ? (
                <RecordFields value={point.value} />
              ) : (
                <p>
                  Observed {caseLabel(item, point).output.toLowerCase()} <b>{shownValue(item, point)}</b>
                </p>
              )}
            </div>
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
                  <small>Keep every field of the recorded result above.</small>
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
          What should stay true?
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
          {limit
            ? 'The checked bound is enforced.'
            : item.fixture
              ? 'Rechecks this test setup and result. Other inputs are outside the rule.'
              : 'Rechecks this exact input and result.'}{' '}
          The description records your intent.{' '}
          {local
            ? 'Private preview only. Export from Rulebook to keep a copy. GitHub stays unchanged.'
            : 'Another maintainer must approve this revision.'}
        </small>
        {example < 0 && <p className="error">Refresh the map to select this result again.</p>}
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <footer>
          <button type="button" className="secondary" onClick={close}>
            Cancel
          </button>
          <button type="submit" className="primary" disabled={!reason.trim() || busy || example < 0}>
            {local ? 'Save rule' : 'Propose rule'}
          </button>
        </footer>
      </form>
    </Dialog>
  )
}
