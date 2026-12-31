import { Gateway, type AppConfig, type Installation } from './github.ts'
import { Store } from './store.ts'
import { ingest } from './reviews.ts'
import { createHash } from 'node:crypto'

// Read public metadata only. An installation token must never be attached to
// a URL supplied through this form, even when the server also hosts the app.
export function publicLink(value: unknown) {
  if (typeof value !== 'string') throw Error('Paste a GitHub pull request link.')
  const match =
    /^https:\/\/github\.com\/([\w-]+\/[\w-][\w.-]*)\/pull\/([1-9]\d{0,8})(?:\/files)?\/?(?:[?#].*)?$/.exec(
      value.trim(),
    )
  if (!match) throw Error('Expected https://github.com/owner/repo/pull/123')
  return { repo: match[1], number: Number(match[2]) }
}
export async function publicReview(db: Store, sid: string, url: string, transport = fetch) {
  const { repo, number } = publicLink(url)
  const gateway = new Gateway({} as AppConfig, transport)
  const installation: Installation = { id: 'public', repo, installation: 0 }
  const meta = await gateway.info(installation, '', number)
  if (meta.base?.repo?.private || meta.base?.repo?.full_name?.toLowerCase() !== repo.toLowerCase())
    throw Error('Use a public repository.')
  const id = 'public-' + createHash('sha256').update(repo.toLowerCase()).digest('hex').slice(0, 16)
  const key = sid + ':' + id
  const space = db.load(key, repo)
  const pull = await gateway.pull(installation, '', number, meta, space.rules)
  const review = await ingest(space, pull)
  db.save(key, space)
  const recent = db.get('recent:' + sid) ?? {}
  recent[id] = repo
  db.put('recent:' + sid, recent, 12 * 3600000)
  return { id, number: review.number }
}
