// Run offline inside the study image. The injected transport supplies the
// same immutable archive to the map, its test follow-up and exact preview.
import { readFileSync } from 'node:fs'
import { createGunzip } from 'node:zlib'
import { Readable } from 'node:stream'
import { extract } from 'tar-stream'
import { publicArchive, ArchiveCapacity } from '../../app/server/archive.ts'
import { mapRepository } from '../../app/server/catalog.ts'
import { Store } from '../../app/server/store.ts'
import { answerQuestion } from '../../app/engine/briefs.ts'
import { runAsAsked } from '../../app/engine/questions.ts'
import { previewPoint } from '../../app/server/preview-point.ts'

const [arm, id, side, paths] = process.argv.slice(2)
const pair = JSON.parse(readFileSync(new URL('pairs.json', import.meta.url))).find(
  (p) => p.id === id,
)
const { repo, question } = pair
const sha = pair[side]
const chunks = []
for await (const chunk of process.stdin) chunks.push(chunk)
const bytes = Buffer.concat(chunks)
const start = process.cpuUsage()

// Over-cap archives use a local regular-file tree with the original per-file
// size limit. No tar member is extracted to disk or dereferenced.
async function tree() {
  const files = new Map()
  const parser = Readable.from([bytes]).pipe(createGunzip()).pipe(extract())
  for await (const e of parser) {
    const { name, size, type } = e.header
    const path = name.split('/').slice(1).join('/')
    const parts = []
    const wanted = type === 'file' && /\.[cm]?[jt]sx?$|^\.parallax\/typescript\.json$/.test(path)
    for await (const chunk of e) if (wanted && size <= 240000) parts.push(chunk)
    if (wanted) files.set(path, parts.length ? Buffer.concat(parts) : null)
  }
  return files
}
let archive, fallback
try {
  archive = await publicArchive(repo, sha, async () => new Response(bytes))
} catch (error) {
  if (!(error instanceof ArchiveCapacity)) throw error
  fallback = await tree()
}
const source = async () => {
  if (!archive) throw new ArchiveCapacity('Tree only')
  return archive
}
const project = { id: repo, repo, installation: 0 }
const gateway = {
  async api(_, path) {
    if (path.endsWith('/' + repo))
      return { private: false, full_name: repo, default_branch: 'pinned' }
    if (path.endsWith('/commits/pinned')) return { sha }
    if (path.endsWith('/trees/' + sha + '?recursive=1'))
      return { tree: [...fallback.keys()].map((path) => ({ path, type: 'blob', mode: '100644' })) }
    throw Error('Unrecognized tree request')
  },
  async source(_, token, rev, path) {
    if (token || rev !== sha || !fallback?.get(path)) throw Error('Missing source')
    return new TextDecoder('utf8', { fatal: true }).decode(fallback.get(path))
  },
}
const db = new Store(':memory:')
const load = (file, batch) => mapRepository(db, repo, gateway, project, '', file, source, batch)
try {
  let map = await load()
  if (arm !== 'A' && map.suggested?.length) map = await load(undefined, map.updated)
  // The same-files comparison is separate. The diagnostic gets no credit in B.
  const requested = new Set(JSON.parse(paths || '[]'))
  if (arm === 'matched') {
    for (const p of requested)
      if (!map.scanned.includes(p) && map.paths.includes(p)) map = await load(p)
    map = { ...map, items: map.items.filter((x) => requested.has(x.path)) }
  }
  const direct = answerQuestion(map, question)
  const preview =
    direct.tier === 'Not checked'
      ? await runAsAsked(map, question, (item, input) =>
          previewPoint(
            map,
            { sha, mapVersion: map.updated, index: map.items.indexOf(item), input },
            project,
            '',
            gateway,
            source,
          ),
        )
      : null
  const target = preview?.choice.item ?? direct.item
  const records = map.items.filter((x) => x.count)
  console.log(
    JSON.stringify({
      id,
      arm,
      side,
      sha,
      tree: !!fallback,
      scanned: map.scanned,
      gaps: map.gaps,
      cpu: process.cpuUsage(start),
      count: records.length,
      items: map.items.length,
      direct: !!preview || direct.tier !== 'Not checked',
      target: target?.name,
      rows: preview?.rows ?? direct.rows ?? (direct.example && [direct.example]),
      candidates:
        arm === 'A'
          ? []
          : records.map((x) => ({
              path: x.path,
              name: x.name,
              unit: x.unit,
              examples: x.examples,
              setup: x.fixture?.steps,
            })),
    }),
  )
} finally {
  db.db.close()
}
