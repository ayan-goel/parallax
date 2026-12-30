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
import { Portal } from './Portal.tsx'
import type { Rule } from '../engine/rules.ts'
import { display } from '../engine/types.ts'
const pages = [
  ['Playground', SquareTerminal],
  ['Reviews', GitPullRequest],
  ['Rulebook', BookOpen],
  ['History', History],
] as const
export function App() {
  const [page, go] = useState(location.hash.slice(1) || 'playground')
  const [rules, set] = useState<Rule[]>(() => JSON.parse(localStorage.getItem('parallax:demo') || '[]'))
  const [toast, say] = useState('')
  useEffect(() => {
    const change = () => {
      go(location.hash.slice(1) || 'playground')
      window.scrollTo(0, 0)
    }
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
                className={page.split('/')[0] === name.toLowerCase() ? 'active' : ''}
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
      {page !== 'playground' ? (
        <Portal
          path={page}
          local={rules}
          remove={(id) => update(rules.map((r) => (r.id === id ? { ...r, active: false } : r)))}
        />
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
          <a href="#rulebook/demo">View rulebook</a>
        </div>
      )}
    </>
  )
}
