// Count exact syntax changes and retain one reason for every untested body.
// The frozen input excludes tests as documented in the sample manifest.
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { join } from 'node:path'
import { typescript } from '../engine/adapters/typescript.ts'
import type { Finding } from '../engine/adapters/contract.ts'
import { scenarios } from './scenarios.ts'
import { readdirSync, existsSync, statSync } from 'node:fs'
const cache = process.argv[2],
  extra = process.argv[3],
  manual = process.argv[4] === 'assisted'
function overlay(id: string, data: Record<string, string>, pr: number) {
  if (!extra || !existsSync(join(extra, id))) return data
  for (const [file, digest] of Object.entries(supplement[id] ?? {})) {
    const bytes = readFileSync(join(extra, id, file))
    if (createHash('sha256').update(bytes).digest('hex') !== digest)
      throw Error('Supplemental source mismatch: ' + file)
    if (file.endsWith('.ts') || file.endsWith('.tsx')) data[file] = bytes.toString()
  }
  if (manual && (pr === 383 || pr === 337))
    data['library.ts'] = Object.keys(data)
      .filter(
        (p) =>
          p.startsWith('src/') &&
          p.endsWith('.ts') &&
          !p.endsWith('parallel.ts') &&
          (pr !== 383 || p.endsWith('isFunction.ts')),
      )
      .map((p) => 'export * from "./' + p + '"')
      .join('\n')
  return data
}
const metadata = (name: string) =>
  JSON.parse(readFileSync('../benchmarks/rulebook/fresh/' + name + '.json', 'utf8'))
const inventory = metadata('cache'),
  supplement = metadata('fixtures/sha256'),
  rows = []
const read = (id: string) =>
  Object.fromEntries(
    Object.entries(inventory[id].files).map(([path, digest]) => {
      const bytes = readFileSync(join(cache, id, path))
      if (createHash('sha256').update(bytes).digest('hex') !== digest)
        throw Error('Source mismatch: ' + path)
      return [path, bytes.toString()]
    }),
  )
for (const pr of metadata('cases')) {
  const findings: Finding[] = [],
    gaps: string[] = []
  const a = overlay(pr.base, read(pr.base), pr.pr),
    b = overlay(pr.head, read(pr.head), pr.pr),
    examples = []
  for (const path of pr.paths) {
    try {
      const report = await typescript.scan({
        base: { path, files: a, localPackages: [pr.repo.split('/')[1]] },
        head: { path, files: b, localPackages: [pr.repo.split('/')[1]] },
        scenarios: manual ? scenarios(pr.pr, path) : [],
      })
      for (const entry of report.comparisons)
        examples.push({
          name: entry.result.name,
          checked: entry.result.checked,
          changed: entry.result.changed,
          first: entry.result.changes[0]?.rows[0],
        })
      findings.push(...report.findings)
      gaps.push(...report.gaps)
    } catch (e) {
      gaps.push(path + ' · ' + (e as Error).message)
    }
  }
  rows.push({ repo: pr.repo, pr: pr.pr, findings, gaps, examples })
}
const all = rows.flatMap((x) => x.findings)
console.log(
  JSON.stringify(
    {
      repositories: new Set(rows.map((x) => x.repo)).size,
      pairs: rows.length,
      changed: all.length,
      proven: all.filter((f) => f.tier === 'proven').length,
      tested: all.filter((f) => f.tier === 'tested').length,
      unchecked: all.filter((f) => f.tier === 'unchecked').length,
      rows,
    },
    null,
    2,
  ),
)
