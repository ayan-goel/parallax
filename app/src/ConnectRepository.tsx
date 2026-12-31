import { useState, useRef } from 'react'
import { ArrowRight, GitBranch, LoaderCircle } from 'lucide-react'
import { request } from './client.ts'

export function ConnectRepository({
  inline = false,
  assistant = false,
}: {
  inline?: boolean
  assistant?: boolean
}) {
  const field = useRef<HTMLInputElement>(null)
  const [url, write] = useState(''),
    [error, fail] = useState(''),
    [pending, wait] = useState(false)
  return (
    <form
      className={inline ? 'repoEntry inlineRepo' : 'repoEntry'}
      onSubmit={async (e) => {
        e.preventDefault()
        if (pending) return
        const name = url
          .trim()
          .replace(/^(?:https:\/\/)?github\.com\//i, '')
          .replace(/\/$/, '')
          .replace(/\.git$/, '')
        if (!/^[\w-]+\/[\w-][\w.-]*$/.test(name)) {
          fail('Paste the main GitHub page for a public repository, such as owner/repo.')
          return
        }
        wait(true)
        fail('')
        try {
          const data = await request<{ id: string }>('connect', { url: name })
          // Re-read the session's list and the exact signed-out project together.
          location.hash = 'map/' + data.id
          location.reload()
        } catch (e) {
          fail((e as Error).message)
          wait(false)
        }
      }}
    >
      <label htmlFor="repo-url">
        {inline ? 'Map a public TypeScript repository' : 'Public GitHub repository'}
      </label>
      <div className="repoInput">
        <GitBranch aria-hidden />
        <input
          id="repo-url"
          ref={field}
          value={url}
          autoCapitalize="off"
          spellCheck={false}
          placeholder="github.com/owner/repository"
          onChange={(e) => {
            write(e.target.value)
            fail('')
          }}
          required
          disabled={pending}
        />
        {inline && (
          <button className="primary" type="submit" disabled={pending}>
            {pending ? <LoaderCircle className="spin" /> : <ArrowRight />}
            {pending ? 'Reading…' : 'Build map'}
          </button>
        )}
      </div>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <small role="status">
        {pending
          ? 'Checking up to six files for examples. This can take a moment.'
          : 'Read only. No login or pull request needed.'}
      </small>
      {inline && !pending && (
        <div className="exampleRepos">
          <span>Try</span>
          {[
            ['Delivery fees', 'tvntvn13/wolt-calculator'],
            ['Loan payments', 'PraveenMarappan/Lend-Easy'],
            ['Approvals', 'MohitSutharOfficial/odoo-expense-management'],
            ...(assistant ? [['Tax with Codex', 'mandnArgiTech/IncomeTaxCalculator']] : []),
          ].map(([label, repo]) => (
            <button
              key={repo}
              type="button"
              className="link"
              aria-pressed={url === repo}
              title={repo}
              onClick={() => {
                write(repo)
                fail('')
                field.current?.focus()
              }}
            >
              {label}
            </button>
          ))}
        </div>
      )}
      {!inline && (
        <footer>
          <a className="link" href="#connect">
            Install GitHub App
          </a>
          <button className="primary" disabled={pending} type="submit">
            {pending ? 'Reading…' : 'Build map'}
            {pending ? <LoaderCircle className="spin" /> : <ArrowRight />}
          </button>
        </footer>
      )}
    </form>
  )
}
