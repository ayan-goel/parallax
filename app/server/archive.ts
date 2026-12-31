import { extract } from 'tar-stream'
import { gunzipSync } from 'node:zlib'
export type Archive = { sha: string; files: Map<string, string> }
const cache = new Map<string, Archive>()
export async function publicArchive(repo: string, sha?: string, transport = fetch) {
  if (!/^[\w-]+\/[\w-][\w.-]*$/.test(repo) || (sha && !/^[0-9a-f]{40}$/.test(sha)))
    throw Error('Invalid repository or commit.')
  const hit = sha && cache.get(repo + sha)
  if (hit) return hit
  // Public source only, with no credentials. Consume regular source blobs
  // in memory. Never extract an archive into the filesystem or follow links.
  const response = await transport(
    'https://codeload.github.com/' + repo + '/tar.gz/' + (sha ?? 'HEAD'),
    { redirect: 'error', credentials: 'omit', signal: AbortSignal.timeout(20000) },
  )
  if (!response.ok || !response.body)
    throw Error('Public source is unavailable. Check the repository name or connect the GitHub App.')
  let size = 0
  const chunks: Buffer[] = []
  for await (const chunk of response.body as any) {
    size += chunk.length
    if (size > 16000000) throw Error('Archive over 16 MB. Use a local checkout or the GitHub App.')
    chunks.push(Buffer.from(chunk))
  }
  const bytes = gunzipSync(Buffer.concat(chunks), { maxOutputLength: 96000000 })
  const id = /\bcomment=([a-f0-9]{40})\n/.exec(bytes.subarray(512, 1024).toString())?.[1]
  if (!id || (sha && sha !== id)) throw Error('Could not verify the archive revision.')
  const parser = extract()
  const files = new Map<string, string>()
  parser.end(bytes)
  let count = 0,
    stored = 0
  for await (const entry of parser) {
    if (++count > 30000) throw Error('Too many entries. Use a local checkout.')
    const path = entry.header.name.split('/').slice(1).join('/')
    const keep =
      entry.header.type === 'file' &&
      path.length <= 512 &&
      path.split('/').every((s) => s && s !== '.' && s !== '..') &&
      (/\.[cm]?[jt]sx?$/.test(path) || path === '.parallax/typescript.json')
    const data: Buffer[] = []
    for await (const chunk of entry)
      if (keep && entry.header.size! <= 240000) data.push(Buffer.from(chunk as Uint8Array))
    if (!keep) continue
    if (files.has(path)) throw Error('Ambiguous archive path.')
    stored += entry.header.size ?? 0
    if (stored > 32000000) throw Error('Source inventory exceeds 32 MB. Use the GitHub App.')
    files.set(
      path,
      entry.header.size! > 240000
        ? ''
        : new TextDecoder('utf-8', { fatal: true }).decode(Buffer.concat(data)),
    )
  }
  const archive = { sha: id, files }
  if (cache.size >= 2) cache.delete(cache.keys().next().value!)
  cache.set(repo + id, archive)
  return archive
}
