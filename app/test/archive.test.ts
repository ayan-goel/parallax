import test from 'node:test'
import assert from 'node:assert/strict'
import { Store } from '../server/store.ts'
import { ArchiveCapacity } from '../server/archive.ts'
import { mapRepository } from '../server/catalog.ts'
import { Gateway, type AppConfig } from '../server/github.ts'

const repo = { repo: 'sample/utils', id: 'sample', installation: 0 },
  sha = 'a'.repeat(40)
const full = async () => {
  throw new ArchiveCapacity('Too much compressed data')
}
test('an oversized archive can use only bounded anonymous metadata and the pinned raw blobs', async () => {
  let raw = 0
  const gh = new Gateway({} as AppConfig, async (url, opts) => {
    assert.equal(opts?.redirect, 'error')
    assert.equal(new Headers(opts?.headers).has('authorization'), false)
    const u = String(url)
    if (u === 'https://api.github.com/repos/sample/utils')
      return Response.json({ full_name: 'sample/utils', default_branch: 'main', private: false })
    if (u.endsWith('/commits/main')) return Response.json({ sha })
    if (u.endsWith('/git/trees/' + sha + '?recursive=1'))
      return Response.json({
        tree: [
          ...Array.from({ length: 9 }, (_, i) => ({
            path: 'src/amount' + i + '.ts',
            type: 'blob',
            mode: '100644',
          })),
          { path: 'hidden.ts', type: 'blob', mode: '120000' },
        ],
      })
    assert.ok(u.startsWith('https://raw.githubusercontent.com/sample/utils/' + sha + '/src/amount'))
    raw++
    return new Response('export function quoted(x:number){return x+1}')
  })
  const db = new Store(':memory:')
  const map = await mapRepository(db, 'test', gh, repo, '', undefined, full)
  assert.equal(raw, 6)
  assert.equal(map.sha, sha)
  assert.equal(map.paths.length, 9)
  assert.equal(map.scanned.length, 6)
  assert.ok(map.items.every((i) => i.count))
  assert.ok(map.gaps.some((g) => g.includes('archive')))
  db.db.close()
})

test('do not retry an unverified archive or trust a private or mismatched repository identity', async () => {
  let reads = 0
  const gh = new Gateway({} as AppConfig, async () => {
    reads++
    return Response.json({ full_name: 'sample/other', private: true, default_branch: 'main' })
  })
  const db = new Store(':memory:')
  await assert.rejects(
    () =>
      mapRepository(db, 'test', gh, repo, '', undefined, async () => {
        throw Error('Revision mismatch')
      }),
    /Revision mismatch/,
  )
  assert.equal(reads, 0)
  await assert.rejects(
    () => mapRepository(db, 'test', gh, repo, '', undefined, full),
    /public repository/,
  )
  assert.equal(reads, 1)
  db.db.close()
})

test('summaries distinguish application paths from helpers without losing ambiguous operations', async () => {
  const { originLabel, ask, rankEntries } = await import('../engine/catalog.ts')
  const item = {
    name: 'cost',
    label: 'Cost',
    unit: 'plain',
    domains: {},
    count: 1,
    examples: [{ input: { n: 1 }, value: 2 }],
    facts: [],
    summary: 'Example',
    path: 'src/cost.ts',
  }
  const support = { ...item, path: 'e2e/cost.ts' },
    demo = { ...item, path: 'docs/examples/cost.ts' }
  const all = [support, demo, item]
  assert.equal(originLabel(support.path), 'Test')
  assert.equal(originLabel('src/contest.ts'), undefined)
  assert.equal(originLabel(demo.path), 'Example')
  assert.equal(rankEntries(all)[0].path, item.path)
  assert.deepEqual(
    all.map((x) => x.path),
    [support.path, demo.path, item.path],
  )
  const answer = ask(all, 'How does cost work?')
  assert.equal(answer.tier, 'Not checked')
  assert.deepEqual(
    answer.choices?.map((x) => x.path),
    [item.path, support.path, demo.path],
  )
})

test('an oversized recursive tree narrows to pinned source subtrees with explicit omissions', async () => {
  const { MetadataCapacity } = await import('../server/github.ts')
  const tree = 'b'.repeat(40)
  const paths: string[] = []
  class Partial extends Gateway {
    override async api(token: string, url: string) {
      assert.equal(token, '')
      paths.push(url)
      if (url === '/repos/sample/utils')
        return { full_name: 'sample/utils', private: false, default_branch: 'main' }
      if (url.endsWith('/commits/main')) return { sha }
      if (url.endsWith(sha + '?recursive=1')) throw new MetadataCapacity()
      if (url.endsWith(sha))
        return {
          tree: [
            { type: 'tree', mode: '040000', sha: tree, path: 'src' },
            { type: 'tree', mode: '040000', sha: 'bad id', path: '../skip' },
          ],
        }
      if (url.endsWith(tree + '?recursive=1'))
        return { tree: [{ type: 'blob', mode: '100644', path: 'price.ts' }] }
      throw Error('Unexpected request')
    }
    override async source(_i: typeof repo, token: string, commit: string, path: string) {
      assert.equal(token, '')
      assert.equal(commit, sha)
      assert.equal(path, 'src/price.ts')
      return 'export function price(amt:number){return amt+1}'
    }
  }
  const db = new Store(':memory:')
  const map = await mapRepository(db, 'test', new Partial({} as AppConfig), repo, '', undefined, full)
  assert.deepEqual(map.paths, ['src/price.ts'])
  assert.ok(map.items[0].count)
  assert.ok(map.gaps.some((g) => g.includes('subtree')))
  assert.equal(paths.length, 5)
  db.db.close()
})

test('one non-UTF-8 source stays unavailable without erasing the rest of a verified archive', async () => {
  const { pack } = await import('tar-stream')
  const { gzipSync } = await import('node:zlib')
  const { publicArchive } = await import('../server/archive.ts')
  const archive = pack()
  archive.entry(
    { name: 'root/charge.ts', pax: { comment: sha } },
    'export function charge(x:number){return x+1}',
  )
  archive.entry({ name: 'root/unknown.ts' }, Buffer.from([0xff, 0xfe, 0xf3]))
  archive.finalize()
  const chunks: Buffer[] = []
  for await (const chunk of archive) {
    assert.ok(Buffer.isBuffer(chunk))
    chunks.push(chunk)
  }
  const result = await publicArchive(
    'demo/billing',
    undefined,
    async () => new Response(gzipSync(Buffer.concat(chunks))),
  )
  assert.equal(result.sha, sha)
  assert.equal(result.files.get('unknown.ts'), '')
  const db = new Store(':memory:')
  const map = await mapRepository(db, 'k', {} as Gateway, repo, '', undefined, async () => result)
  assert.ok(map.gaps.some((g) => g.includes('UTF-8')))
  assert.ok(map.items.find((i) => i.name === 'charge')?.count)
  assert.ok(map.items.find((i) => i.path === 'unknown.ts')?.gap)
  db.db.close()
})
