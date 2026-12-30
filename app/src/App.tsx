import React, { useState, useEffect } from 'react'
import {
  BookOpen,
  History,
  GitPullRequest,
  SquareTerminal,
  ArrowRight,
  ChevronRight,
  Check,
  Trash2,
} from 'lucide-react'
import '@fontsource-variable/dm-sans'
import '@fontsource-variable/source-serif-4'
import '@fontsource/ibm-plex-mono/400.css'
import '@fontsource/ibm-plex-mono/500.css'
import './style.css'
import './theme.css'
import { Playground } from './Playground.tsx'
import { Dialog } from './Dialog.tsx'
import type { Rule } from '../engine/rules.ts'
import { display } from '../engine/types.ts'
const pages = [
  ['Playground', SquareTerminal],
  ['Reviews', GitPullRequest],
  ['Rulebook', BookOpen],
  ['History', History],
] as const
export function Records({
  rules,
  history,
  retire,
}: {
  rules: Rule[]
  history: boolean
  retire?: (id: string) => void
}) {
  const [focus, set] = useState<Rule>()
  const visible = rules.filter((r) => history || r.active)
  return (
    <main>
      <div className="pageHeader">
        <div>
          <h1>{history ? 'History' : 'Rulebook'}</h1>
          <p>
            {history ? 'The decisions behind your rules.' : 'The results future changes must preserve.'}
          </p>
        </div>
      </div>
      <div className="records">
        {visible.map((r) => (
          <button key={r.id} onClick={() => set(r)}>
            <span className={'badge ' + (r.decision === 'Bug' ? 'red' : '')}>
              {r.active ? r.decision : 'Retired'}
            </span>
            <div>
              <b>{r.reason}</b>
              <small>
                {r.operation} · {r.points.length} inputs · {r.owner} ·{' '}
                {new Date(r.created).toLocaleDateString()}
              </small>
            </div>
            <ChevronRight />
          </button>
        ))}
      </div>
      {!visible.length && (
        <div className="zero">
          <BookOpen />
          <h2>{history ? 'No decisions yet' : 'No saved rules yet'}</h2>
          <p>Review a change in the playground to save the result you expect.</p>
          <a className="primary" href="#playground">
            Open playground <ArrowRight />
          </a>
        </div>
      )}
      {focus && (
        <Dialog title={focus.reason} close={() => set(undefined)}>
          <p>
            {focus.path} · {focus.operation} · {focus.owner}
          </p>
          <p>{focus.scope}</p>
          <div className="scroll">
            {focus.points.map((p, i) => (
              <div className="evidenceRow" key={i}>
                <code>{JSON.stringify(p.input)}</code>
                <b>{display(p.expected, focus.unit)}</b>
              </div>
            ))}
          </div>
          {retire && focus.active && (
            <footer>
              <button
                className="secondary"
                onClick={() => {
                  retire(focus.id)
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
    </main>
  )
}
export function App() {
  const [page, go] = useState(location.hash.slice(1) || 'playground')
  const [rules, set] = useState<Rule[]>(() => JSON.parse(localStorage.getItem('parallax:demo') || '[]'))
  const [toast, say] = useState('')
  useEffect(() => {
    const change = () => go(location.hash.slice(1) || 'playground')
    window.addEventListener('hashchange', change)
    return () => window.removeEventListener('hashchange', change)
  }, [])
  useEffect(() => {
    const t = setTimeout(() => say(''), 3500)
    return () => clearTimeout(t)
  }, [toast])
  function update(next: Rule[]) {
    localStorage.setItem('parallax:demo', JSON.stringify(next))
    set(next)
  }
  return (
    <>
      <header className="top">
        <div className="topInner">
          <a href="#playground" className="brand">
            <img src="/icon.svg" />
            Parallax
          </a>
          <nav>
            {pages.map(([name, Icon]) => (
              <a
                key={name}
                className={page === name.toLowerCase() ? 'active' : ''}
                href={'#' + name.toLowerCase()}
              >
                <Icon />
                {name}
              </a>
            ))}
          </nav>
          <a className="secondary connect" href="#reviews">
            Connect GitHub <ArrowRight />
          </a>
        </div>
      </header>
      {page === 'rulebook' || page === 'history' ? (
        <Records
          rules={rules}
          history={page === 'history'}
          retire={(id) => update(rules.map((r) => (r.id === id ? { ...r, active: false } : r)))}
        />
      ) : page === 'reviews' ? (
        <main>
          <h1>Repository reviews</h1>
          <p>GitHub is not configured on this server.</p>
        </main>
      ) : (
        <Playground
          rules={rules}
          save={(r) => {
            update([r, ...rules])
            say('Rule saved in this browser')
          }}
        />
      )}
      {toast && (
        <div role="status" className="toast">
          <Check />
          {toast}
          <a href="#rulebook">View rulebook</a>
        </div>
      )}
    </>
  )
}
