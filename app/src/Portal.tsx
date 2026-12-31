import { coverageGroups } from '../engine/observations.ts'
import { AgentSetup } from './AgentSetup.tsx'
import { MapPage } from './Map.tsx'
import { ConnectRepository } from './ConnectRepository.tsx'
import { PublicLink } from './PublicLink.tsx'
import { useState, useEffect } from 'react'
import {
  ArrowLeft,
  ChevronDown,
  Plus,
  FolderGit2,
  ArrowRight,
  GitPullRequest,
  GitMerge,
  RefreshCw,
  ExternalLink,
  Download,
  Check,
  LoaderCircle,
  ChevronRight,
} from 'lucide-react'
import { status, type Space, type Review } from '../engine/review.ts'
import type { Rule } from '../engine/rules.ts'
import { download, request } from './client.ts'
import { Report } from './Report.tsx'
import { Decision } from './Decision.tsx'
import { Dialog } from './Dialog.tsx'
import { Editor } from './Editor.tsx'
import { Records } from './Records.tsx'
import './portal.css'
type Account = {
  personalPlanner?: boolean
  configured: boolean
  login: string | null
  install: string | null
  repos: { id: string; name: string }[]
}
type Update = (body: Record<string, unknown>) => Promise<Space>
function Badge({ pr }: { pr: Review }) {
  const label = status(pr)
  return (
    <span
      className={
        'badge ' +
        (label === 'Changes requested'
          ? 'red'
          : label === 'Needs review' || label === 'Incomplete' || label === 'Samples reviewed'
            ? 'warn'
            : '')
      }
    >
      {label}
    </span>
  )
}
function Connect({ account }: { account: Account }) {
  return (
    <section className="setup">
      <h2>Private repositories and GitHub checks</h2>
      {!account.configured ? (
        <>
          <p>
            This server can read public code. Private access and posting checks require a configured
            GitHub App.
          </p>
          <details>
            <summary>What does setup require?</summary>
            <p>
              A server administrator must register the app and set up its credentials, callback and
              webhook. See the{' '}
              <a
                className="textLink"
                href="https://github.com/ayan-goel/parallax/blob/main/app/README.md#private-github-app-setup"
                target="_blank"
                rel="noreferrer"
              >
                installation guide
              </a>
              .
            </p>
          </details>
        </>
      ) : (
        <div className="buttons">
          {!account.login ? (
            <a className="primary" href="/api/auth/login">
              Sign in with GitHub <ArrowRight />
            </a>
          ) : (
            <>
              <a className="primary" href={account.install!}>
                Select repositories <ExternalLink />
              </a>
              <button
                className="secondary"
                onClick={async () => {
                  await request('logout', {})
                  location.reload()
                }}
              >
                Sign out of {account.login}
              </button>
            </>
          )}
        </div>
      )}
    </section>
  )
}
function Pull({ pr, space, update, id }: { pr: Review; space: Space; update: Update; id: string }) {
  const [choice, select] = useState<{ i: number; j: number; k?: number }>()
  const label = status(pr)
  return (
    <>
      <a className="link back" href={'#reviews/' + id}>
        <ArrowLeft />
        All reviews
      </a>
      <div className="pageHeader">
        <div>
          <h1>{pr.title}</h1>
          <p>
            {space.name} · #{pr.number} · {pr.author} · <code>{pr.head.slice(0, 8)}</code>
          </p>
        </div>
        <Badge pr={pr} />
      </div>
      {label === 'Samples reviewed' && (
        <p className="notice">
          The generated examples have been reviewed. Other inputs remain unchecked. GitHub still requires
          attention.
        </p>
      )}
      {id === 'demo' && (
        <div className="panel demo">
          <div>
            <span className="eyebrow">Sample change</span>
            <p>
              {pr.state === 'merged'
                ? 'Try a later edit and see which rules still hold.'
                : pr.number === 42
                  ? 'Shipping drops to $6. Members still pay the old rate at $100 and get free shipping above $100.'
                  : 'A later edit brings back free shipping at $100. Check the rulebook.'}
            </p>
          </div>
          {pr.state === 'merged' ? (
            <button
              className="primary"
              onClick={() =>
                void update({ action: 'demo', operation: 'retry' })
                  .then((s) => (location.hash = 'reviews/demo/' + s.reviews[0].number))
                  .catch(() => {})
              }
            >
              Try a later edit <ArrowRight />
            </button>
          ) : label === 'Checks passed' ? (
            <button
              className="primary"
              onClick={() => void update({ action: 'demo', operation: 'merge' }).catch(() => {})}
            >
              <GitMerge />
              Simulate merge
            </button>
          ) : label === 'Changes requested' ? (
            <button
              className="secondary"
              onClick={() => void update({ action: 'demo', operation: 'fix' }).catch(() => {})}
            >
              Apply sample fix <ArrowRight />
            </button>
          ) : null}
        </div>
      )}
      {id !== 'demo' && (
        <div className="buttons">
          <a
            href={'https://github.com/' + space.name + '/pull/' + pr.number}
            target="_blank"
            rel="noreferrer"
            className="secondary"
          >
            Open on GitHub
            <ExternalLink />
          </a>
          {id.startsWith('public-') ? (
            <span className="badge">Private preview · read only</span>
          ) : (
            <button
              className="secondary"
              onClick={() => void update({ action: 'sync', number: pr.number }).catch(() => {})}
            >
              <RefreshCw />
              Retry
            </button>
          )}
        </div>
      )}
      {pr.findings && !!pr.findings.length && (
        <div className="findings panel">
          <h2>Coverage</h2>
          <div className="pills">
            {(['proven', 'tested', 'unchecked'] as const).map((k) => (
              <span
                key={k}
                className={'badge ' + (k === 'unchecked' ? 'warn' : k === 'tested' ? 'neutral' : '')}
              >
                {pr.findings!.filter((f) => f.tier === k).length} {k === 'unchecked' ? 'not checked' : k}
              </span>
            ))}
          </div>
          {coverageGroups(pr.findings).map((group) => (
            <details key={group.name} open={group.unknown > 0 && group.rows.length <= 6}>
              <summary>
                {group.name} · {group.rows.length} {group.rows.length === 1 ? 'entry' : 'entries'} ·{' '}
                {group.unknown} not checked
              </summary>
              {group.rows.map((f, index) => (
                <div className="finding" key={index}>
                  <span className={'badge ' + (f.tier === 'unchecked' ? 'warn' : '')}>
                    {f.tier === 'unchecked' ? 'Not checked' : f.tier}
                  </span>
                  <div>
                    <b>{f.symbol}</b> ·{' '}
                    <code>
                      {f.path} · line {f.line}
                    </code>
                    <p>{f.reason}</p>
                  </div>
                </div>
              ))}
            </details>
          ))}
          <small>
            Groups follow file names. Tested means examples only. Nested functions are listed separately.
            Missing paths and dependency effects can leave gaps.
          </small>
        </div>
      )}
      {pr.gaps.map((g, i) => (
        <div key={i} className="notice">
          Not checked · {g}
        </div>
      ))}
      {pr.violations.map((v) => (
        <div key={v.id} className={v.failed || v.gap ? 'notice' : 'success'}>
          <b>{space.rules.find((r) => r.id === v.id)?.reason}</b> ·{' '}
          {v.gap ||
            (v.failed
              ? v.failed + (v.failed === 1 ? ' failing example' : ' failing examples')
              : v.checked + ' expectations met')}
          {v.first && (
            <p>
              {JSON.stringify(v.first.input)} · Expected {JSON.stringify(v.first.expected)}, received{' '}
              {JSON.stringify(v.first.actual)}
            </p>
          )}
        </div>
      ))}
      {pr.files.map((f, i) => (
        <section className="file" key={i}>
          <details>
            <summary>
              <code>
                {f.path} · {f.result.name}
              </code>{' '}
              · View source
            </summary>
            <div className="workspace editors">
              <Editor value={f.before} other={f.after} />
              <Editor value={f.after} other={f.before} after />
            </div>
          </details>
          <Report
            result={f.result}
            decisions={f.result.changes.map((_, j) => pr.decisions[i + '.' + j])}
            select={
              pr.state !== 'open'
                ? undefined
                : (change, row) =>
                    select({
                      i,
                      j: f.result.changes.indexOf(change),
                      k: row ? change.rows.indexOf(row) : undefined,
                    })
            }
          />
        </section>
      ))}
      {pr.state === 'open' && space.rules.some((r) => r.pending && r.pr === pr.number) && (
        <p>
          Intended changes are pending. They activate only after the reviewed revision merges. New
          commits require fresh review.
        </p>
      )}
      {choice && (
        <Decision
          local={id.startsWith('public-')}
          result={pr.files[choice.i].result}
          index={choice.j}
          single={choice.k}
          close={() => select(undefined)}
          save={async (decision, reason) => {
            await update({
              action: 'decide',
              file: choice.i,
              index: choice.j,
              single: choice.k,
              number: pr.number,
              head: pr.head,
              decision,
              reason,
            })
          }}
        />
      )}
    </>
  )
}
export function Portal({
  path,
  local,
  remove,
}: {
  path: string
  local: Rule[]
  remove: (id: string) => void
}) {
  const [view, requested, n] = path.split('/')
  const id = requested || sessionStorage.getItem('parallax:project') || 'demo'
  const [account, setAccount] = useState<Account>()
  const [space, set] = useState<Space>()
  const [problem, fail] = useState(''),
    [busy, lock] = useState(false)
  const [confirmation, confirm] = useState('')
  useEffect(() => {
    if (!confirmation) return
    const timer = window.setTimeout(() => confirm(''), 4000)
    return () => window.clearTimeout(timer)
  }, [confirmation])
  const [retiring, retire] = useState<Rule>(),
    [reason, write] = useState('')
  useEffect(() => {
    let active = true
    set(undefined)
    confirm('')
    fail('')
    sessionStorage.setItem('parallax:project', id)
    request<Account>('account')
      .then(async (a) => {
        if (!active) return
        setAccount(a)
        const data = await request<Space>('projects/' + id)
        if (active) set(data)
      })
      .catch((e) => {
        if (active) fail(e.message)
      })
    return () => {
      active = false
    }
  }, [id])
  async function update(body: Record<string, unknown>) {
    if (busy) throw Error('Please wait for this review to update.')
    lock(true)
    fail('')
    try {
      const data = await request<Space>('projects/' + id, { ...body, version: space!.version })
      set(data)
      // A successful request may create a pending proposal rather than an active rule.
      if (body.action === 'create')
        confirm(data.rules[0]?.pending ? 'Rule proposed for review' : 'Rule saved')
      if (body.action === 'retire') confirm('Rule retired')
      return data
    } catch (e) {
      fail((e as Error).message)
      throw e
    } finally {
      lock(false)
    }
  }
  const pr = space?.reviews.find((r) => r.number === Number(n))
  const projectSelect = (
    <div className="projectBar">
      <div className="project">
        <FolderGit2 aria-hidden />
        {account?.repos.length ? (
          <>
            <select
              aria-label="Repository"
              value={id}
              onChange={(e) => (location.hash = view + '/' + e.target.value)}
            >
              <option value="demo">Northstar / checkout</option>
              {account?.repos.map((r) => (
                <option key={r.id} value={r.id}>
                  {r.name}
                </option>
              ))}
            </select>
            <ChevronDown aria-hidden />
          </>
        ) : (
          <b>
            Northstar<span> / checkout</span>
          </b>
        )}
        {id === 'demo' && <small>Sample</small>}
        {busy && <LoaderCircle aria-label="Updating repository" className="spin" />}
      </div>
      <a className="secondary addRepo" href="#connect" aria-label="Add repository">
        <Plus />
        <span className="longAdd">Add repository</span>
        <span className="shortAdd">Add repo</span>
      </a>
    </div>
  )
  const bars = (
    <>
      {space && account && projectSelect}
      {confirmation && (
        <div className="toast" role="status">
          <Check />
          {confirmation}
        </div>
      )}
      {problem && (
        <div className="error" role="alert">
          {problem}{' '}
          <button className="link" onClick={() => location.reload()}>
            Retry
          </button>
        </div>
      )}
    </>
  )
  if (view === 'connect' && account)
    return (
      <main className="connectPage">
        <a className="link back" href={space ? '#map/' + id : '#map/demo'}>
          <ArrowLeft />
          Back to map
        </a>
        <h1>Add a repository</h1>
        <p>Paste a public TypeScript repository to check up to six files on its default branch.</p>
        <ConnectRepository assistant={!!account.personalPlanner} />
        <section className="connectAlternatives">
          <h2>Review a pull request</h2>
          <p>Check a specific change by pasting its GitHub link.</p>
          <PublicLink />
        </section>
        <Connect account={account} />
      </main>
    )
  if (!space || !account)
    return (
      <main className="recovery">
        {!problem ? (
          <div className="loading" role="status">
            Loading repository…
          </div>
        ) : (
          <div className="empty">
            <h1>Couldn’t open this repository</h1>
            <p role="alert">{problem}</p>
            <div className="buttons">
              <button className="primary" onClick={() => location.reload()}>
                Retry
              </button>
              <a className="secondary" href="#map/demo">
                Open sample
              </a>
              {account && (
                <a className="secondary" href="#connect">
                  Add repository
                </a>
              )}
            </div>
          </div>
        )}
      </main>
    )
  if (view === 'map' || view === 'ask')
    return (
      <main>
        {bars}
        <MapPage
          key={id}
          assistant={!!account.personalPlanner}
          view={view}
          choosing={n === 'new'}
          update={update}
          space={space}
          id={id}
        />
      </main>
    )
  if (view === 'reviews')
    return (
      <main>
        {bars}
        {pr ? (
          <Pull key={pr.head} pr={pr} space={space} update={update} id={id} />
        ) : (
          <>
            <div className="pageHeader">
              <div>
                <h1>Pull requests</h1>
                <p>See which inputs produce different results after a code change.</p>
              </div>
              {/^\d+$/.test(id) && (
                <form
                  className="buttons"
                  onSubmit={(e) => {
                    e.preventDefault()
                    const number = Number(new FormData(e.currentTarget).get('pr'))
                    void update({ action: 'sync', number })
                      .then(() => (location.hash = 'reviews/' + id + '/' + number))
                      .catch(() => {})
                  }}
                >
                  <input
                    className="numberField"
                    aria-label="Pull number"
                    name="pr"
                    placeholder="PR number"
                    type="number"
                    min="1"
                    required
                  />
                  <button className="primary">Check PR</button>
                </form>
              )}
            </div>
            <PublicLink />
            {n && <div className="notice">This review isn’t available in this workspace.</div>}
            {space.reviews.length ? (
              <div className="records">
                {space.reviews.map((r) => (
                  <button
                    key={r.number}
                    onClick={() => (location.hash = 'reviews/' + id + '/' + r.number)}
                  >
                    <GitPullRequest />
                    <div>
                      <b>{r.title}</b>
                      <small>
                        #{r.number} · {r.author} · {r.files.length} comparisons
                      </small>
                    </div>
                    <Badge pr={r} />
                    <ChevronRight />
                  </button>
                ))}
              </div>
            ) : id === 'demo' ? (
              <div className="sampleLaunch">
                <div>
                  <h2>Try a sample review</h2>
                  <p>
                    Should a member get free shipping at exactly $100? Review the change and decide what
                    the code should do.
                  </p>
                  <button
                    className="primary"
                    disabled={busy}
                    onClick={() =>
                      void update({ action: 'demo', operation: 'start' })
                        .then(() => (location.hash = 'reviews/demo/42'))
                        .catch(() => {})
                    }
                  >
                    Review sample PR <ArrowRight />
                  </button>
                </div>
                <div className="ticket">
                  <GitPullRequest />
                  Northstar / checkout <b>#42</b>
                  <div className="strike">subtotal &gt; 100</div>
                  <div className="new">subtotal &gt;= 100</div>
                </div>
              </div>
            ) : (
              <div className="empty">
                <h2>No reviews yet</h2>
                <p>
                  {id.startsWith('public-')
                    ? 'Paste a public pull request link above to compare the two revisions.'
                    : 'Enter the number of an existing pull request to check it.'}
                </p>
              </div>
            )}
          </>
        )}
      </main>
    )
  const history = view === 'history'
  const rules = id === 'demo' ? [...local, ...space.rules] : space.rules
  const hasRules = rules.some((r) => r.active || r.pending)
  return (
    <main>
      {bars}
      <div className="pageHeader">
        <div>
          <h1>{history ? 'History' : 'Rulebook'}</h1>
          <p>
            {history
              ? 'Rule changes and review decisions for this repository.'
              : 'Expected results and limits for this repository.'}
          </p>
        </div>
        {!history && hasRules && (
          <div className="buttons">
            <a className="primary" href={'#map/' + id + '/new'}>
              <Plus /> New rule
            </a>
            {space.rules.some((r) => r.active) && (
              <button className="secondary" onClick={() => download(space)}>
                <Download />
                Export agent rules
              </button>
            )}
          </div>
        )}
      </div>

      {history ? (
        <div className="timeline">
          {[
            ...space.events,
            ...(id === 'demo' ? local : []).map((r) => ({
              at: r.created,
              actor: 'You',
              action: r.decision,
              detail: r.reason,
              number: 0,
              head: 'Playground',
            })),
          ]
            .sort((a, b) => b.at.localeCompare(a.at))
            .map((e, i) => (
              <section key={i}>
                <span className="dot" />
                <div>
                  <div className="line">
                    <b>
                      {e.action} · {e.actor}
                    </b>
                    <time>{new Date(e.at).toLocaleString()}</time>
                  </div>
                  <p>{e.detail}</p>
                  {!!e.number && (
                    <a className="link" href={'#reviews/' + id + '/' + e.number}>
                      PR #{e.number} · {e.head.slice(0, 8)}
                    </a>
                  )}
                </div>
              </section>
            ))}
          {!space.events.length && (id !== 'demo' || !local.length) && (
            <div className="empty">
              <h2>No decisions yet</h2>
              <p>Save a rule or review a change to record who decided what and why.</p>
              <div className="buttons">
                <a className="primary" href={'#map/' + id}>
                  Choose a behavior
                </a>
                <a className="secondary" href={'#reviews/' + id}>
                  Review a pull request
                </a>
              </div>
            </div>
          )}
        </div>
      ) : (
        <Records
          tools={space.rules.some((r) => r.active) ? <AgentSetup sample={id === 'demo'} /> : null}
          selected={n}
          project={id}
          key={id}
          approve={(rule) => update({ action: 'approve', id: rule.id })}
          rules={rules}
          retire={(rule) => {
            retire(rule)
            write('')
          }}
        />
      )}
      {retiring && (
        <Dialog title="Retire this rule?" close={() => retire(undefined)}>
          <p>{retiring.reason}</p>
          <label>
            Why should it stop applying?
            <textarea value={reason} onChange={(e) => write(e.target.value)} />
          </label>
          <footer>
            <button className="secondary" onClick={() => retire(undefined)}>
              Cancel
            </button>
            <button
              className="primary"
              disabled={!reason.trim() || busy}
              onClick={async () => {
                try {
                  if (retiring.source === 'playground') remove(retiring.id)
                  else await update({ action: 'retire', id: retiring.id, reason })
                  retire(undefined)
                } catch {}
              }}
            >
              Retire rule
            </button>
          </footer>
        </Dialog>
      )}
    </main>
  )
}
