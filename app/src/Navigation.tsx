import { useEffect, useState } from 'react'
import {
  BookOpen,
  CirclePlay,
  GitPullRequest,
  History,
  Map as MapIcon,
  Menu,
  MessageSquare,
  SquareTerminal,
  Plus,
} from 'lucide-react'
import { Dialog } from './Dialog.tsx'

const pages = [
  ['map', 'Behavior map', MapIcon],
  ['ask', 'Ask', MessageSquare],
  ['rulebook', 'Rulebook', BookOpen],
  ['reviews', 'Pull requests', GitPullRequest],
  ['history', 'History', History],
] as const

function Brand() {
  return (
    <a className="brand" href="#map">
      <img src="/icon.svg" alt="" />
      Parallax
    </a>
  )
}

function Links({ page, close }: { page: string; close?: () => void }) {
  return (
    <nav aria-label="Workspace">
      {pages.map(([id, label, Icon]) => (
        <a key={id} href={'#' + id} onClick={close} aria-current={page === id ? 'page' : undefined}>
          <Icon />
          {label}
        </a>
      ))}
      <hr />
      <a href="#playground" aria-current={page === 'playground' ? 'page' : undefined} onClick={close}>
        <SquareTerminal />
        Playground
      </a>
      <a href="#tour" onClick={close}>
        <CirclePlay />
        Guided demo <small>90s</small>
      </a>
    </nav>
  )
}

export function Navigation({ page }: { page: string }) {
  const [menu, toggle] = useState(false)
  useEffect(() => {
    toggle(false)
    const name =
      pages.find(([id]) => id === page)?.[1] ?? (page === 'playground' ? 'Playground' : 'Add repository')
    document.title = name + ' · Parallax'
  }, [page])
  return (
    <>
      <a
        className="skip"
        href="#content"
        onClick={(e) => {
          e.preventDefault()
          document.getElementById('content')?.focus()
        }}
      >
        Skip to content
      </a>
      <header className="workspaceNav">
        <Brand />
        <Links page={page} />
        <button
          className="secondary navMenu"
          onClick={() => toggle(true)}
          aria-expanded={menu}
          aria-haspopup="dialog"
        >
          <Menu />
          Menu
        </button>
      </header>
      {menu && (
        <Dialog title="Navigation" close={() => toggle(false)}>
          <Links page={page} close={() => toggle(false)} />
          <a className="secondary" href="#connect" onClick={() => toggle(false)}>
            <Plus />
            Add repository
          </a>
        </Dialog>
      )}
    </>
  )
}
