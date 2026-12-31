// Capture only bounded, inert public source files. Analyze a local snapshot
// through the same selection and worker path as the anonymous repository map.
import { createHash } from 'node:crypto'
import { existsSync, readFileSync, writeFileSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { Store } from '../server/store.ts'
import { mapRepository } from '../server/catalog.ts'
import { Gateway, type AppConfig } from '../server/github.ts'
import { publicArchive } from '../server/archive.ts'
import { ask, tier } from '../engine/catalog.ts'
import { inventory } from '../engine/adapters/typescript.ts'
import { parse } from '../engine/runtime.ts'

const [stage, folder, mode] = process.argv.slice(2)
const dir = '../benchmarks/rulebook/maps/'
if (
  !['discovery', 'replication', 'transfer'].includes(stage) ||
  !folder ||
  !['fetch', 'run'].includes(mode)
)
  throw Error('Expected STAGE CACHE fetch|run')
const list: string[] = JSON.parse(readFileSync(dir + 'selection.json', 'utf8'))[stage]
type Pin = { repo: string; sha?: string; sha256?: string; gap?: string }
const manifest = dir + stage + '-pins.json'
const pins: Pin[] = existsSync(manifest) ? JSON.parse(readFileSync(manifest, 'utf8')) : []
const digest = (s: string) => createHash('sha256').update(s).digest('hex')
mkdirSync(folder, { recursive: true })
const rows = []
for (const repo of list) {
  const file = join(folder, repo.replace('/', '-') + '.json')
  const pin = pins.find((p) => p.repo === repo)
  if (mode === 'fetch' && !existsSync(file) && !pin?.gap) {
    try {
      const { sha, files } = await publicArchive(repo, pin?.sha)
      writeFileSync(file, JSON.stringify({ sha, files: [...files] }), { flag: 'wx', mode: 0o600 })
    } catch (e) {
      if (pin) throw e
      pins.push({ repo, gap: (e as Error).message })
      continue
    }
  }
  if (pin?.gap) {
    rows.push(pin)
    continue
  }
  const raw = readFileSync(file, 'utf8')
  const data = JSON.parse(raw)
  if (pin) {
    if (pin.sha !== data.sha || pin.sha256 !== digest(raw)) throw Error('Snapshot differs for ' + repo)
  } else if (mode === 'fetch') pins.push({ repo, sha: data.sha, sha256: digest(raw) })
  else throw Error('Unpinned repository')
  if (mode === 'fetch') continue
  const archive = { sha: String(data.sha), files: new Map<string, string>(data.files) }
  const db = new Store(':memory:')
  try {
    const map = await mapRepository(
      db,
      repo,
      new Gateway({} as AppConfig),
      { repo, id: repo, installation: 0 },
      '',
      undefined,
      async () => archive,
    )
    const entries = [],
      empty = []
    for (const path of map.scanned) {
      const text = archive.files.get(path) ?? ''
      let ops
      try {
        ops = inventory(path, text)
      } catch {
        empty.push({ path, gap: 'Parse failure' })
        continue
      }
      if (!ops.size) {
        empty.push({ path, gap: text ? 'No body' : 'Unavailable' })
        continue
      }
      for (const [name, op] of ops) {
        const item = map.items.find((i) => i.name === name && i.path === path)
        const proof = item?.facts.filter((f) => f.proof).map((f) => f.field)
        let reason = item?.gap
        if (!item) reason = 'No operation record'
        else if (!reason && !proof?.length) {
          try {
            const p = parse(text)
            reason = !p.params.some((p) => p.kind === 'number')
              ? 'No numeric input bound'
              : !p.params.some((p) =>
                    item.examples.every(
                      (e) =>
                        typeof e.value === 'number' &&
                        typeof e.input[p.name] === 'number' &&
                        e.value <= Number(e.input[p.name]),
                    ),
                  )
                ? 'No supported bound fits observed outputs'
                : 'Translation, domain or solver unavailable'
          } catch (e) {
            reason = 'Formal translation unavailable. ' + (e as Error).message.slice(0, 115)
          }
        }
        const answer = ask(map.items, 'How does ' + name + ' work?')
        entries.push({
          path,
          name,
          line: op.line,
          top: op.standalone,
          tier: item ? tier(item) : 'Not checked',
          calls: item?.count ?? 0,
          omitted: item?.omitted?.length || 0,
          answer: !!item && answer.item === item && !!answer.example,
          reason,
          proof: proof?.length ? proof : undefined,
          scenario: item?.fixture?.title,
        })
      }
    }
    const measured = entries.filter((x) => x.calls > 0)
    rows.push({
      repo,
      sha: map.sha,
      paths: map.paths.length,
      selected: map.scanned,
      empty,
      gaps: map.gaps,
      counts: {
        bodies: entries.length,
        observed: measured.length,
        proven: entries.filter((e) => e.proof).length,
        answers: entries.filter((e) => e.answer).length,
      },
      entries,
    })
  } catch (e) {
    rows.push({ repo, sha: archive.sha, gap: (e as Error).message })
  } finally {
    db.db.close()
  }
}
console.log(JSON.stringify(mode === 'fetch' ? pins : rows, null, 2))
