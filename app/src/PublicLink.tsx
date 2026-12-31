import { useState } from 'react'
import { ArrowRight, LoaderCircle, GitPullRequest } from 'lucide-react'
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
        <label htmlFor="public-pr">Try a public GitHub pull request</label>
        <div className="paste">
          <GitPullRequest />
          <input
            id="public-pr"
            placeholder="https://github.com/owner/repo/pull/123"
            type="url"
            required
            value={url}
            onChange={(e) => set(e.target.value)}
          />
          <button className="primary" disabled={pending}>
            {pending ? <LoaderCircle className="spin" /> : <ArrowRight />}
            {pending ? 'Reading…' : 'Review PR'}
          </button>
        </div>
        <div className="under">
          <small>Read only. No login, comments or changes to the repository.</small>
          <button
            type="button"
            className="link"
            onClick={() => set('https://github.com/vueuse/vueuse/pull/3001')}
          >
            Try a real example
          </button>
        </div>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
      </form>
    </section>
  )
}
