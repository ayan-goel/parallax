import { inputFor } from '../engine/trials.ts'
import type { Catalog, Example } from '../engine/catalog.ts'
import { publicArchive } from './archive.ts'
import { snapshot } from './snapshot.ts'
import { testPoint } from './run.ts'
import type { Gateway, Installation } from './github.ts'

type Request = { index: number; sha: string; mapVersion: string; input: unknown }
export async function previewPoint(
  map: Catalog | undefined,
  body: Request,
  project: Installation,
  token: string,
  gh: Gateway,
  archive = publicArchive,
): Promise<Example> {
  if (
    !map ||
    map.sha !== body.sha ||
    map.updated !== body.mapVersion ||
    !Number.isInteger(body.index) ||
    !map.items[body.index]
  )
    throw Error('Refresh the map before testing another input.')
  const item = map.items[body.index]
  const input = inputFor(item, body.input)
  // Resolve the target and revision from the authorized map. A client can
  // neither supply a program nor redirect a private source request.
  const files = !token && !map.treeOnly ? await archive(project.repo, map.sha) : undefined
  if (files && files.sha !== map.sha) throw Error('The source revision changed.')
  const source = await snapshot(item.path, async (p) => {
    if (!files) return gh.source(project, token, map.sha, p)
    const text = files.files.get(p)
    if (!text) throw Error('Missing source')
    return text
  })
  const row = await testPoint(source, item, input)
  if (!row || JSON.stringify(row.input) !== JSON.stringify(input))
    throw Error('This input could not be replayed reliably. No rule was created.')
  return row
}
