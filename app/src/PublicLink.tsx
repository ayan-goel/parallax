import { useState } from 'react'
import { LoaderCircle, GitPullRequest } from 'lucide-react'
import { request } from './client.ts'
export function PublicLink() {
  const [url, set] = useState(''),
    [pending, lock] = useState(false),
    [error, fail] = useState('')
  return (
    <section className="panel publicLink">
      <form
        onSubmit={async (e) => {
          e.preventDefault()
          lock(true)
          fail('')
          try {
            if (
              !/^https:\/\/github\.com\/[\w-]+\/[\w-][\w.-]*\/pull\/[1-9]\d{0,8}(?:\/files)?\/?(?:[?#].*)?$/.test(
                url.trim(),
              )
            )
              throw Error(
                'Use the full pull request URL, such as https://github.com/owner/repo/pull/123',
              )
            const id = await request<{ id: string; number: number }>('public', { url })
            location.hash = 'reviews/' + id.id + '/' + id.number
            location.reload()
          } catch (e) {
            fail((e as Error).message)
          } finally {
            lock(false)
          }
        }}
      >
        <label htmlFor="public-pr">Public pull request URL</label>
        <div className="paste">
          <GitPullRequest />
          <input
            id="public-pr"
            placeholder="https://github.com/owner/repo/pull/123"
            type="url"
            required
            value={url}
            aria-invalid={!!error}
            aria-describedby={error ? 'pr-error' : 'pr-help'}
            onChange={(e) => {
              set(e.target.value)
              fail('')
            }}
          />
          <button className="primary" disabled={pending}>
            {pending ? <LoaderCircle className="spin" /> : null}
            {pending ? 'Reading…' : 'Review PR'}
          </button>
        </div>
        <div className="under">
          <small id="pr-help">Read only. Parallax won’t post a comment or a check.</small>
          <button
            type="button"
            className="link"
            onClick={() => {
              set('https://github.com/vueuse/vueuse/pull/3001')
              fail('')
            }}
          >
            Try a real example
          </button>
        </div>
        {error && (
          <p id="pr-error" className="error" role="alert">
            {error}
          </p>
        )}
      </form>
    </section>
  )
}
