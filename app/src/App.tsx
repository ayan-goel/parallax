import { useState, useEffect } from 'react'
import { Check } from 'lucide-react'
import { Navigation } from './Navigation.tsx'
import '@fontsource-variable/dm-sans'
import '@fontsource/ibm-plex-mono/400.css'
import '@fontsource/ibm-plex-mono/500.css'
import './style.css'
import './theme.css'
import { Playground } from './Playground.tsx'
import { LoanTour } from './LoanTour.tsx'
import { Portal } from './Portal.tsx'
import type { Rule } from '../engine/rules.ts'
export function App() {
  const [page, go] = useState(location.hash.slice(1) || 'map')
  const [rules, set] = useState<Rule[]>(() => JSON.parse(localStorage.getItem('parallax:demo') || '[]'))
  const [toast, say] = useState('')
  useEffect(() => {
    const change = () => {
      go(location.hash.slice(1) || 'map')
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
  if (page === 'tour' || page.startsWith('tour/')) return <LoanTour key={page} id={page.split('/')[1]} />
  return (
    <div className="shell">
      <Navigation page={page.split('/')[0]} />
      <div id="content" tabIndex={-1}>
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
      </div>
      {toast && (
        <div role="status" className="toast">
          <Check />
          {toast}
          <a href="#rulebook/demo">View rulebook</a>
        </div>
      )}
    </div>
  )
}
