// Do not choose a file by its measured outcome. Try the public map's saved
// suggestions and an equally sized continuation from the frozen file list.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { createHash } from 'node:crypto'
import { mapRepository, saveMap } from '../server/catalog.ts'
import { Store } from '../server/store.ts'
import { Gateway, type AppConfig } from '../server/github.ts'
import type { Catalog, Behavior } from '../engine/catalog.ts'
import { inventory } from '../engine/adapters/typescript.ts'
const [stage, folder, mode] = process.argv.slice(2)
if (
  !['financeApps', 'stores', 'financial', 'money', 'replication', 'decimals', 'apps', 'state'].includes(
    stage,
  ) ||
  !folder ||
  !['new', 'prior'].includes(mode)
)
  throw Error('Pass GROUP CACHE new|prior')
const root = '../benchmarks/rulebook/state/'
const read = (k: string) => JSON.parse(readFileSync(root + stage + '-' + k + '.json', 'utf8'))
const rows = []
const prior = mode === 'prior' ? read('index') : undefined
for (const pin of read('pins')) {
  const { repo, sha } = pin
  if (pin.gap) {
    rows.push({ repo, gap: pin.gap })
    continue
  }
  const source = readFileSync(join(folder, repo.replace('/', '-') + '.json'), 'utf8')
  if (createHash('sha256').update(source).digest('hex') !== pin.sha256)
    throw Error('Wrong source snapshot.')
  const files = new Map<string, string>(JSON.parse(source).files)
  const db = new Store(':memory:')
  const fetchLocal = async () => ({ sha, files })
  const load = (selected?: string, batch?: string) =>
    mapRepository(
      db,
      repo,
      new Gateway({} as AppConfig),
      { repo, id: repo, installation: 0 },
      '',
      selected,
      fetchLocal,
      batch,
    )
  function count(paths: string[], map: Catalog) {
    const obs = map.items.filter((i) => i.count > 0 && paths.includes(i.path))
    const ownership = new Map<string, Set<Behavior>>()
    const sites = (item: Behavior) =>
      (item.fixture?.steps ?? [])
        .filter((s) => item.examples.some((x) => x.input.step === s.step))
        .map((s) => JSON.stringify([s.path, s.line, s.expression]))
    for (const item of map.items)
      for (const key of sites(item)) {
        const set = ownership.get(key) ?? new Set()
        set.add(item)
        ownership.set(key, set)
      }
    let bodies = 0
    const unavailable = []
    for (const p of paths)
      try {
        bodies += inventory(p, files.get(p) ?? '').size
      } catch {
        unavailable.push(p)
      }
    return {
      paths,
      bodies,
      unavailable,
      observed: obs.length,
      independent: obs.filter(
        (i) => !i.fixture?.steps || sites(i).some((k) => ownership.get(k)?.size === 1),
      ).length,
      operations: obs.map((i) => [
        i.name,
        i.count,
        i.fixture?.steps ? 'setup' : i.facts.length ? 'limit' : 'examples',
      ]),
    }
  }
  try {
    const first = await load()
    const fixed = prior?.find((v: { repo: string }) => v.repo === repo)
    const suggested: string[] = fixed?.suggested.paths ?? (first.suggested ?? []).map((t) => t.path)
    const control: string[] =
      fixed?.control.paths ??
      first.paths.filter((p) => !first.scanned.includes(p)).slice(0, suggested.length)
    async function picked(paths: string[]) {
      saveMap(db, repo, first)
      let map = first
      for (const p of paths) map = await load(p)
      return map
    }
    const extra =
      mode === 'new' && suggested.length ? await load(undefined, first.updated) : await picked(suggested)
    const ordinary = await picked(control)
    rows.push({
      repo,
      sha,
      first: count(first.scanned, first),
      suggested: count(suggested, extra),
      control: count(control, ordinary),
    })
  } catch (e) {
    rows.push({ repo, sha, gap: (e as Error).message })
  } finally {
    db.db.close()
  }
}
console.log(JSON.stringify(rows, null, 2))
