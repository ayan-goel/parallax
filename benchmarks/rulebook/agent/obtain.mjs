// Run in the Parallax checkout. Only public files from the ten registered
// commits enter the offline bundle. The data never becomes host code.
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { createHash } from 'node:crypto'
import { Gateway } from '../../../app/server/github.ts'
import { plans } from './plans.mjs'
const root = process.argv[2]
if (!root) throw Error('Provide an output directory for the temporary offline bundle.')
const pins = JSON.parse(readFileSync(new URL('revisions.json', import.meta.url)))
const expected = JSON.parse(readFileSync(new URL('files.json', import.meta.url)))
const reader = new Gateway({})
mkdirSync(root, { recursive: true, mode: 0o700 })
for (const [i, repo] of pins.entries()) {
  const selected = plans.filter((p) => p.id === i + 1)
  const paths = [
    ...new Set(
      selected.flatMap((p) => [
        p.path,
        ...(p.sources ?? []),
        ...(p.csv ? [p.csv] : []),
        ...(p.reference ?? []),
      ]),
    ),
  ]
  const files = {}
  for (const path of paths) {
    const raw = await reader.source(repo, '', repo.sha, path)
    if (createHash('sha256').update(raw).digest('hex') !== expected[i][path])
      throw Error('Source identity mismatch for ' + path)
    files[path] = raw
  }
  writeFileSync(join(root, String(i + 1) + '.json'), JSON.stringify(files), { mode: 0o600 })
}
