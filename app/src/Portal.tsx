import { coverageGroups } from '../engine/observations.ts'
import { AgentSetup } from './AgentSetup.tsx'
import { MapPage } from './Map.tsx'
import { PublicLink } from './PublicLink.tsx'
import { useState, useEffect } from 'react'
import {
  ArrowLeft,
  ArrowRight,
  GitPullRequest,
  GitMerge,
  BookOpen,
  RefreshCw,
  ExternalLink,
  Download,
  Check,
  ShieldCheck,
  LoaderCircle,
  ChevronRight,
} from 'lucide-react'
import { status, type Space, type Review } from '../engine/review.ts'
import { requiresV3, type Rule } from '../engine/rules.ts'
import { request } from './client.ts'
import { Report } from './Report.tsx'
import { Decision } from './Decision.tsx'
import { Dialog } from './Dialog.tsx'
import { Editor } from './Editor.tsx'
import { Records } from './Records.tsx'
import './portal.css'
type Account = {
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
    <div className="panel setup">
      <span className="eyebrow">Repository access</span>
      <h2>Start with your default branch</h2>
      <p>
        Choose repositories to map their current behavior. Save the outcomes your team relies on, then
        check them when code changes.
      </p>
      {!account.configured ? (
        <>
          <div className="notice">
            This preview has no GitHub App credentials. You can explore a public repository from Map or
            try the sample workspace.
          </div>
          <details>
            <summary>What does setup require?</summary>
            <p>
              The server operator registers a GitHub App, supplies its credentials and configures the
              callback and webhook URLs. No credentials belong in the playground. See the installation
              guide in app/README.md.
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
    </div>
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
            <span className="eyebrow">Sample pull request</span>
            <p>
              {pr.state === 'merged'
                ? 'Try a later edit and see which rules still hold.'
                : pr.number === 42
                  ? 'Lower shipping to $6. Members should get free shipping only above $100. Keep the old price at exactly $100.'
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
              Refresh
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
function download(space: Space) {
  // Older agents assume all limits are upper bounds on standalone functions.
  // Require the newer reader if the export would change that interpretation.
  const data = {
    version: space.rules.some((r) => r.active && requiresV3(r))
      ? 3
      : space.rules.some((r) => r.active && (r.limit?.direction === 'lower' || r.limit?.isolated))
        ? 2
        : 1,
    repository: space.name,
    revision: space.version,
    rules: space.rules.filter((r) => r.active),
  }
  const link = document.createElement('a')
  link.href = URL.createObjectURL(
    new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' }),
  )
  link.download = 'parallax-rules.json'
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 5000)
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
  const [retiring, retire] = useState<Rule>(),
    [reason, write] = useState('')
  useEffect(() => {
    let active = true
    set(undefined)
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
    <div className="project">
      <select
        aria-label="Repository"
        value={id}
        onChange={(e) => (location.hash = view + '/' + e.target.value)}
      >
        <option value="demo">Sample · Northstar</option>
        {account?.repos.map((r) => (
          <option key={r.id} value={r.id}>
            {r.name}
          </option>
        ))}
      </select>
      {busy && <LoaderCircle className="spin" />}
    </div>
  )
  const bars = (
    <>
      {projectSelect}
      {problem && (
        <div className="error">
          {problem}{' '}
          <button className="link" onClick={() => location.reload()}>
            Refresh
          </button>
        </div>
      )}
    </>
  )
  if (!space || !account)
    return (
      <main>
        {bars}
        {!problem ? (
          <div className="empty">Loading your workspace…</div>
        ) : (
          account && <Connect account={account} />
        )}
      </main>
    )
  if (view === 'map' || view === 'ask')
    return (
      <main>
        {problem && <div className="error">{problem}</div>}
        <MapPage
          key={id}
          selector={account.repos.length ? projectSelect : null}
          view={view}
          update={update}
          space={space}
          id={id}
        />
      </main>
    )
  if (view === 'connect')
    return (
      <main>
        <h1>Connect GitHub</h1>
        <p>Try a public pull request or link your team's repositories.</p>
        <Connect account={account} />
        <div className="spacer" />
        <PublicLink />
        <a className="link back" href="#reviews/demo">
          Explore the sample repository <ArrowRight />
        </a>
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
                <p>Review the behavior a change will introduce.</p>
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
                    style={{ margin: 0, width: 110 }}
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
                  <span className="eyebrow">Interactive example · 3 minutes</span>
                  <h2>A discount at the wrong boundary</h2>
                  <p>
                    Walk through a shipping change, reject a subtle mistake and try the fix. See your
                    decisions catch the next regression.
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
              <div className="empty">Enter a pull request number to check an existing PR.</div>
            )}
            <Connect account={account} />
          </>
        )}
      </main>
    )
  const history = view === 'history'
  const rules = id === 'demo' ? [...local, ...space.rules] : space.rules
  return (
    <main>
      {bars}
      <div className="pageHeader">
        <div>
          <h1>{history ? 'History' : 'Rulebook'}</h1>
          <p>
            {history ? 'Who decided what, and why.' : 'The outcomes your next change must preserve.'}
          </p>
        </div>
        {!history && (
          <div className="buttons">
            <a className="primary" href={'#map/' + id}>
              Write a rule <ArrowRight />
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
      {!history && space.rules.some((r) => r.active) && <AgentSetup sample={id === 'demo'} />}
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
              Your first decision will appear here.{' '}
              <a className="link" href="#reviews">
                Browse reviews <ArrowRight />
              </a>
            </div>
          )}
        </div>
      ) : (
        <Records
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
