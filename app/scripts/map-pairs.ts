// Evaluate only the preregistered historical changes. Read raw source
// by commit in fetch mode, then resolve dependencies offline in run mode.
import { readFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs'
import { join } from 'node:path'
import { createHash } from 'node:crypto'
import { publicArchive } from '../server/archive.ts'
import { snapshot } from '../server/snapshot.ts'
import { collect } from '../server/collect.ts'
import { scan } from '../server/run.ts'
import type { Finding } from '../engine/adapters/contract.ts'
type Pair = { repo: string; gap?: string; head: string; base: string; paths: string[] }
const [cache, mode] = process.argv.slice(2)
if (!cache || !['fetch', 'run'].includes(mode)) throw Error('Use CACHE fetch|run')
const dir = '../benchmarks/rulebook/maps/'
const pins: Record<string, string> = existsSync(dir + 'pair-pins.json')
  ? JSON.parse(readFileSync(dir + 'pair-pins.json', 'utf8'))
  : {}
const cases: Pair[] = JSON.parse(readFileSync(dir + 'pairs.json', 'utf8'))
mkdirSync(cache, { recursive: true })
async function get(repo: string, id: string) {
  const destination = join(cache, id + '.json')
  if (mode === 'fetch' && !existsSync(destination)) {
    const { files } = await publicArchive(repo, id)
    writeFileSync(destination, JSON.stringify([...files]), { flag: 'wx', mode: 0o600 })
  }
  const data = readFileSync(destination, 'utf8')
  const digest = createHash('sha256').update(data).digest('hex')
  if (mode === 'fetch' && !pins[id]) pins[id] = digest
  if (pins[id] !== digest) throw Error('Snapshot mismatch')
  return new Map<string, string>(JSON.parse(data))
}
const rows = []
for (const p of cases) {
  if (p.gap) {
    rows.push({ repo: p.repo, gap: p.gap })
    continue
  }
  const paths = p.paths.filter(
    (path) =>
      /\.[cm]?tsx?$/.test(path) && !/(?:\.(?:d|test|spec)\.[cm]?tsx?$|(?:^|\/)tests?\/)/.test(path),
  )
  if (!paths.length) {
    rows.push({ repo: p.repo, gap: 'No TypeScript implementation paths' })
    continue
  }
  const a = await get(p.repo, p.base),
    b = await get(p.repo, p.head)
  if (mode === 'fetch') continue
  const findings: Finding[] = [],
    examples = [],
    gaps = []
  for (const path of paths) {
    async function side(data: Map<string, string>) {
      const read = async (k: string) => {
        const s = data.get(k)
        if (!s) throw Error('Absent')
        return s
      }
      if (!data.has(path)) return { path, files: {} }
      return collect(await snapshot(path, read), [...data.keys()], p.repo.split('/')[1], read)
    }
    try {
      const report = await scan({ base: await side(a), head: await side(b) })
      findings.push(...report.findings)
      gaps.push(...report.gaps)
      for (const c of report.comparisons) {
        examples.push({
          path,
          name: c.result.name,
          checked: c.result.checked,
          changed: c.result.changed,
          first: c.result.changes[0]?.rows[0],
        })
      }
    } catch (e) {
      gaps.push(path + ' · ' + (e as Error).message)
    }
  }
  rows.push({ repo: p.repo, paths, findings, gaps, examples })
}
console.log(JSON.stringify(mode === 'fetch' ? pins : rows, null, 2))
