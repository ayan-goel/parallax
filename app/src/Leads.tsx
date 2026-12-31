import { ArrowRight, FileSearch, ExternalLink } from 'lucide-react'
import { readable, type Behavior, type Catalog } from '../engine/catalog.ts'
import { relatedPaths, sourceLeads, nextStep, leadTitle } from '../engine/leads.ts'

export function Leads({
  map,
  paths,
  items = [],
  policy = false,
  repo,
  busy,
  inspect,
}: {
  map: Catalog
  paths: string[]
  items?: Behavior[]
  policy?: boolean
  repo: string
  busy: boolean
  inspect: (path: string) => void
}) {
  const source = (path: string) =>
    /^[\w-]+\/[\w.-]+$/.test(repo) &&
    /^[a-f0-9]{40}$/.test(map.sha) &&
    path.split('/').every((k) => k && k !== '.' && k !== '..')
      ? 'https://github.com/' +
        repo +
        '/blob/' +
        map.sha +
        '/' +
        path.split('/').map(encodeURIComponent).join('/')
      : undefined
  const overflow = policy ? relatedPaths(map, 'approval', map.otherPaths ?? []) : []
  const files = [...overflow.slice(0, 2), ...paths]
    .filter((p) => !items.some((i) => i.path === p))
    .slice(0, items.length ? 2 : 4)
  if (!files.length && !items.length) return null
  const fileList = (
    <div className="pathLeads">
      <b>Places to look</b>
      <small>Filename matches only. These files have no verified answer.</small>
      {files.map((p) => {
        const tried = map.scanned.includes(p)
        const outside = overflow.includes(p)
        const link = source(p)
        return (
          <div key={p}>
            <span>
              {p}
              <small>
                {outside
                  ? 'JavaScript · outside this TypeScript map'
                  : tried
                    ? 'Inspected · see the map for results'
                    : p.endsWith('.tsx')
                      ? 'TypeScript with JSX'
                      : 'TypeScript'}
              </small>
            </span>
            {!outside && !tried ? (
              <button className="link" disabled={busy} onClick={() => inspect(p)}>
                <FileSearch />
                Check file
              </button>
            ) : (
              link && (
                <a className="link" href={link} target="_blank" rel="noreferrer">
                  View source
                  <ExternalLink />
                </a>
              )
            )}
          </div>
        )
      })}
    </div>
  )
  if (!items.length) return fileList
  return (
    <>
      <div className="sourceLeads">
        {items.slice(0, 2).map((item) => {
          const info = item.sourceHint!
          const link = source(item.path)
          return (
            <div className="sourceLead" key={item.path + item.name}>
              <div>
                <b>{leadTitle(item)}</b>
                <small>Source only</small>
              </div>
              <p>{nextStep(item)}</p>
              {!!info.parameters.length && <p>Inputs · {info.parameters.map(readable).join(', ')}</p>}
              {!!info.imports.length && <p>References · {info.imports.join(', ')}</p>}
              {link ? (
                <a className="link" target="_blank" rel="noreferrer" href={link + '#L' + info.line}>
                  {item.path} · line {info.line} <ExternalLink />
                </a>
              ) : (
                <small>
                  {item.path} · line {info.line}
                </small>
              )}
              <details>
                <summary>Why this is unchecked</summary>
                <code>
                  {item.name} · {item.gap}
                </code>
              </details>
            </div>
          )
        })}
      </div>
      {!!files.length && (
        <details>
          <summary>Other files to check</summary>
          {fileList}
        </details>
      )}
    </>
  )
}

export function MissingBehavior({
  map,
  repo,
  busy,
  inspect,
  approval,
}: {
  map: Catalog
  repo: string
  busy: boolean
  inspect: (p: string) => void
  approval: string[]
}) {
  if (!map.items.length && !map.paths.length)
    return (
      <div className="empty">
        Try a repository with TypeScript source files. A declaration file alone has no code to run.
      </div>
    )
  const hasExamples = map.items.some((i) => !i.gap && i.examples.length)
  const policy = !!(approval.length || relatedPaths(map, 'approval', map.otherPaths ?? []).length)
  const items = sourceLeads(map, policy ? 'approve' : '')
  const paths = policy ? approval : relatedPaths(map, 'money')
  return (
    <div className="firstGap">
      <span className="badge warn">Not checked</span>
      <h2>
        {policy ? 'Approval decisions' : hasExamples ? 'Calculations to check' : 'No usable result yet'}
      </h2>
      <p>
        {policy
          ? 'No replay established who can approve a request. A helper or a visible button alone cannot settle that question.'
          : hasExamples
            ? 'Some helpers ran. These other calculations still need examples.'
            : 'We couldn’t replay a result in the files inspected so far. Source clues can help you decide what to test next.'}
      </p>
      <Leads {...{ map, repo, busy, inspect, paths, items, policy }} />
      {!paths.length && !!map.paths.find((p) => !map.scanned.includes(p)) && (
        <button
          className="link"
          onClick={() => document.querySelector<HTMLInputElement>('.catalogHead input')?.focus()}
        >
          Find another file <ArrowRight />
        </button>
      )}
    </div>
  )
}
