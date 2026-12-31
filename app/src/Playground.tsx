import { useState, useRef, useEffect } from 'react'
import {
  ChevronDown,
  Play,
  SlidersHorizontal,
  RotateCcw,
  LoaderCircle,
  TriangleAlert,
  ArrowRight,
  Code2,
} from 'lucide-react'
import { presets } from '../engine/examples.ts'
import type { Result, Options, Pair } from '../engine/types.ts'
import { request } from './client.ts'
import { Editor } from './Editor.tsx'
import { Report, type PickChange } from './Report.tsx'
import { Scope } from './Scope.tsx'
import { Dialog } from './Dialog.tsx'
import { Decision } from './Decision.tsx'
import { selection, conflict, assertions, type Rule, type Violation } from '../engine/rules.ts'
export function Playground({ rules, save }: { rules: Rule[]; save: (r: Rule) => void }) {
  const [focus, pick] = useState<{ i: number; j?: number }>()
  const [checks, mark] = useState<Violation[]>([])
  const [decisions, record] = useState<string[]>([])

  const [preset, choose] = useState(Object.keys(presets)[0])
  const [pair, set] = useState<Pair>(presets[preset])
  const [result, show] = useState<Result>()
  const [error, fail] = useState('')
  const [busy, wait] = useState(false),
    [settings, scope] = useState(false),
    [help, guide] = useState(false)
  const serial = useRef(0)
  async function compare(next: Pair) {
    const key = ++serial.current
    wait(true)
    record([])
    mark([])
    fail('')
    show(undefined)
    try {
      const data = await request<Result>('analyze', next)
      if (serial.current === key) {
        show(data)
        const applicable = rules.filter((r) => r.active && r.operation === data.name)
        if (applicable.length) {
          const status = await request<Violation[]>('enforce', { source: next.after, rules: applicable })
          if (serial.current === key) mark(status)
        }
      }
    } catch (e) {
      if (serial.current === key) fail((e as Error).message)
    } finally {
      if (serial.current === key) wait(false)
    }
  }
  useEffect(() => {
    void compare(pair)
  }, [])
  function edit(next: Pair) {
    serial.current++
    wait(false)
    set(next)
    show(undefined)
    fail('')
  }
  function reset(name: string) {
    choose(name)
    set(presets[name])
    void compare(presets[name])
  }
  function apply(options: Options) {
    scope(false)
    const next = { ...pair, options }
    set(next)
    void compare(next)
  }
  const select: PickChange = (change, row) => {
    if (result)
      pick({ i: result.changes.indexOf(change), j: row ? change.rows.indexOf(row) : undefined })
  }
  const domains = result?.domains ?? pair.options?.domains ?? {}
  return (
    <main className="playground">
      <div className="pageHeader">
        <div>
          <h1>Playground</h1>
          <p>Edit either TypeScript function, then compare the results on the same inputs.</p>
        </div>
        <div className="buttons">
          <div className="dropdown">
            <Code2 />
            <select aria-label="Example" value={preset} onChange={(e) => reset(e.target.value)}>
              {Object.keys(presets).map((k) => (
                <option key={k}>{k}</option>
              ))}
            </select>
            <ChevronDown />
          </div>
          <button
            className="secondary icon"
            title="Reset example"
            aria-label="Reset example"
            onClick={() => reset(preset)}
          >
            <RotateCcw />
          </button>
        </div>
      </div>
      <form
        onSubmit={(e) => {
          e.preventDefault()
          void compare(pair)
        }}
        onKeyDown={(e) => {
          if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
            e.preventDefault()
            void compare(pair)
          }
        }}
      >
        <div className="workspace">
          <div className="editors">
            <Editor
              value={pair.before}
              other={pair.after}
              onChange={(v) => {
                if (v !== pair.before) edit({ ...pair, before: v })
              }}
            />
            <Editor
              after
              value={pair.after}
              other={pair.before}
              onChange={(v) => {
                if (v !== pair.after) edit({ ...pair, after: v })
              }}
            />
          </div>
          <div className="toolbar">
            <button type="button" className="tool" onClick={() => scope(true)}>
              <SlidersHorizontal />
              Edit inputs
            </button>
            <div className="range">
              {Object.entries(domains).map(([k, v]) => (
                <button type="button" key={k} onClick={() => scope(true)}>
                  {k} <b>{'values' in v ? v.values.join(', ') : v.min + ' … ' + v.max}</b>
                </button>
              ))}
              {!Object.keys(domains).length && <span>Infer from function</span>}
            </div>
            <span className="grow" />
            <button className="primary" disabled={busy} type="submit">
              {busy ? <LoaderCircle className="spin" /> : <Play fill="currentColor" />}
              {busy ? 'Comparing…' : 'Compare'}
              <kbd>{/Mac|iPhone|iPad/.test(navigator.platform) ? '⌘' : 'Ctrl'} ↵</kbd>
            </button>
          </div>
        </div>
      </form>
      {error && (
        <div className="errorBox" role="alert">
          <TriangleAlert />
          <div>
            <b>Comparison incomplete</b>
            <p>{error}</p>
            <button className="link" onClick={() => guide(true)}>
              Supported TypeScript <ArrowRight />
            </button>
          </div>
        </div>
      )}
      {checks.map((c) => (
        <div className={c.failed || c.gap ? 'notice' : 'success'} key={c.id}>
          {rules.find((r) => r.id === c.id)?.reason} ·{' '}
          {c.gap ||
            (c.failed
              ? c.failed + (c.failed === 1 ? ' failing input' : ' failing inputs')
              : c.checked + ' checks passed')}
        </div>
      ))}
      {result && focus && (
        <Decision
          local
          result={result}
          index={focus.i}
          single={focus.j}
          close={() => pick(undefined)}
          save={async (decision, reason) => {
            const { rows, scope } = selection(result, focus.i, focus.j)
            const r: Rule = {
              id: crypto.randomUUID(),
              operation: result.name,
              path: 'Playground',
              owner: 'You',
              decision,
              reason,
              scope,
              source: 'playground',
              unit: result.unit,
              created: new Date().toISOString(),
              active: true,
              points: assertions(rows, decision),
            }
            const prior = conflict(rules, r)
            if (prior) throw Error('Conflicts with “' + prior.reason + '”. Review that rule first.')
            save(r)
            if (focus.j === undefined) {
              const next = [...decisions]
              next[focus.i] = decision
              record(next)
            }
          }}
        />
      )}
      {result ? (
        <Report result={result} select={select} decisions={decisions} />
      ) : (
        !error && (
          <div className="empty">
            {busy ? 'Running both versions…' : 'Compare again to see the new results.'}
          </div>
        )
      )}
      <button className="link help" onClick={() => guide(true)}>
        Which functions can I compare?
      </button>
      {settings && (
        <Scope options={{ domains, unit: pair.options?.unit }} close={() => scope(false)} save={apply} />
      )}
      {help && (
        <Dialog title="What gets checked?" close={() => guide(false)}>
          <p>
            Paste a standalone TypeScript function on each side. Use the same name and typed arguments.
            Start with numbers, booleans, or strings. Use constants, if statements, arithmetic, Math
            rounding and return values.
          </p>
          <p>
            Choose Edit inputs to set your range. Integer ranges are inclusive. The comparison runs both
            functions in a restricted QuickJS sandbox. More than 12,000 combinations trigger sampling. A
            match applies only to checked inputs.
          </p>
          <p>
            You can also compare dense number arrays, simple array sums, slices and explicit errors.
            Imports, external calls, database behavior and objects are outside scope. This finite
            comparison cannot prove the behavior of your whole program. Pasted code is sent to this
            server to compare it. Keep secrets out.
          </p>
        </Dialog>
      )}
    </main>
  )
}
