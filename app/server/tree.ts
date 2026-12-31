import { originLabel } from '../engine/catalog.ts'
import { MetadataCapacity, type Gateway } from './github.ts'
type Entry = { path: string; sha: string; type: string; mode: string }
type Tree = { tree: Entry[]; truncated?: boolean; partial?: boolean }

export function pathPriority(path: string) {
  // Paths are hints only. Token boundaries avoid counting "generate" and
  // "migrate" as prices just because they contain the letters "rate".
  const parts = path
    .replace(/([a-z])([A-Z])/g, '$1 $2')
    .toLowerCase()
    .split(/[^a-z0-9]+/)
  return (
    (originLabel(path) ? -24 : 0) +
    (parts.includes('src') ? 3 : 0) +
    (parts.some((p) =>
      ['math', 'utils', 'utilities', 'util', 'format', 'calc', 'calculate', 'round'].includes(p),
    )
      ? 4
      : 0) +
    (parts.some((p) =>
      [
        'fees',
        'fee',
        'price',
        'amount',
        'rate',
        'tax',
        'refund',
        'shipping',
        'charge',
        'total',
        'discount',
        'quota',
      ].includes(p),
    )
      ? 7
      : 0) +
    (path.endsWith('.ts') ? 1 : 0)
  )
}

export async function readTree(gh: Gateway, token: string, api: string, sha: string): Promise<Tree> {
  const get = (id: string, recursive: boolean): Promise<Tree> =>
    gh.api(token, api + '/git/trees/' + id + (recursive ? '?recursive=1' : ''))
  try {
    return await get(sha, true)
  } catch (error) {
    if (token || !(error instanceof MetadataCapacity)) throw error
  }
  // Large monorepos may exceed the metadata budget even without any blobs.
  // Read only a bounded set of directories, always by immutable tree id.
  const queue = [{ prefix: '', id: sha, recursive: false }]
  const entries: Entry[] = []
  let requests = 0
  while (queue.length && requests++ < 5 && entries.length < 15000) {
    const next = queue.shift()!
    let value: Tree
    try {
      value = await get(next.id, next.recursive)
    } catch (e) {
      if (!(e instanceof MetadataCapacity) || !next.recursive) throw e
      queue.unshift({ ...next, recursive: false })
      continue
    }
    for (const row of value.tree) {
      if (
        !row.path ||
        row.path.length > 512 ||
        row.path.split('/').some((s) => !s || s === '.' || s === '..')
      )
        continue
      const name = next.prefix + row.path
      if (row.type === 'blob' && /\.[cm]?[jt]sx?$|^\.parallax\/typescript\.json$/.test(name)) {
        entries.push({ ...row, path: name })
        if (entries.length >= 15000) break
      } else if (
        !next.recursive &&
        row.type === 'tree' &&
        row.mode === '040000' &&
        /^[a-f0-9]{40}$/.test(row.sha) &&
        !row.path.startsWith('.')
      ) {
        queue.push({
          id: row.sha,
          prefix: name + '/',
          recursive: !['packages', 'modules', 'apps'].includes(row.path),
        })
      }
    }
    const score = (path: string) =>
      pathPriority(path) + (/^(src|packages|modules|lib|code)\/$/.test(path) ? 3 : 0)
    queue.sort((a, b) => score(b.prefix) - score(a.prefix))
  }
  return { tree: entries, partial: true }
}
