// Load a separately reviewed package manifest. Never discover allowlists
// from project-controlled files or follow a registry URL in a lockfile.
import { createHash } from 'node:crypto'
import { unpackGuest } from '../../server/packages.ts'
export type Pins = {
  lock: string
  sha256: string
  packages: Record<string, { version: string; integrity: string; entry: string }>
}
export async function lockedFiles(
  pins: Pins,
  lock: string,
  read: (name: string, url: string) => Promise<Response>,
) {
  if (
    !['pnpm-lock.yaml', 'package-lock.json'].includes(pins.lock) ||
    createHash('sha256').update(lock).digest('hex') !== pins.sha256
  )
    throw Error('Reviewed lock bytes differ.')
  const list = Object.entries(pins.packages)
  if (!list.length || list.length > 10) throw Error('Use one to ten reviewed dependencies.')
  const files: Record<string, string> = Object.create(null)
  let total = 0
  for (const [name, item] of list) {
    if (
      !/^[a-z0-9][a-z0-9._-]*$/.test(name) ||
      !/^\d+\.\d+\.\d+$/.test(item.version) ||
      !/^sha512-[A-Za-z0-9+/]{86}==$/.test(item.integrity) ||
      !lock.includes(item.integrity) ||
      !/^([\w.-]+\/)*[\w.-]+\.[cm]?js$/.test(item.entry)
    )
      throw Error('Review package names, versions, entries and integrity pins.')
    const r = await read(
      name,
      'https://registry.npmjs.org/' + name + '/-/' + name + '-' + item.version + '.tgz',
    )
    if (!r.ok || !r.body) throw Error('Missing approved archive.')
    let bytes = 0
    const chunks: Buffer[] = []
    for await (const c of r.body as any) {
      if ((bytes += c.length) > 2000000 || (total += c.length) > 8000000)
        throw Error('Archive budget exceeded.')
      chunks.push(Buffer.from(c))
    }
    Object.assign(files, await unpackGuest(name, item, Buffer.concat(chunks), item.entry))
  }
  return files
}
