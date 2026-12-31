// The prefetcher is separate from the evaluator. Only operators can opt in
// package names. Lockfiles select content by integrity, never by URL.
import { createHash } from 'node:crypto'
import { gunzipSync } from 'node:zlib'
import { extract } from 'tar-stream'
export async function preparePackage(name: string, lock: string, transport = fetch) {
  const item = JSON.parse(lock)?.packages?.['node_modules/' + name]
  if (
    !/^(?:@[\w-]+\/)?[a-z0-9][\w-]*$/i.test(name) ||
    !item ||
    !/^\d+\.\d+\.\d+$/.test(item.version) ||
    item.hasInstallScript ||
    !/^sha512-[a-zA-Z0-9+/]+=*$/.test(item.integrity)
  )
    throw Error('Expected a locked, script-free package.')
  const url =
    'https://registry.npmjs.org/' + name + '/-/' + name.split('/').at(-1) + '-' + item.version + '.tgz'
  if (item.resolved !== url) throw Error('Unsupported registry or package alias.')
  const res = await transport(url, {
    redirect: 'error',
    credentials: 'omit',
    signal: AbortSignal.timeout(10000),
  })
  if (!res.ok || !res.body) throw Error('Dependency unavailable.')
  const chunks: Buffer[] = []
  let size = 0
  for await (const chunk of res.body as any) {
    size += chunk.length
    if (size > 2_000_000) throw Error('Compressed package over budget.')
    chunks.push(Buffer.from(chunk))
  }
  const downloaded = Buffer.concat(chunks)
  return unpackGuest(name, item, downloaded)
}

// The local offline test worker may additionally supply an operator-selected
// root entry. Hosted requests retain the stricter simple-main requirement.
export async function unpackGuest(
  name: string,
  item: { version: string; integrity: string },
  downloaded: Buffer,
  rootEntry?: string,
) {
  if (
    !/^(?:@[\w-]+\/)?[a-z0-9][\w.-]*$/i.test(name) ||
    !/^\d+\.\d+\.\d+$/.test(item.version) ||
    downloaded.length > 2_000_000
  )
    throw Error('Invalid package snapshot.')
  if ('sha512-' + createHash('sha512').update(downloaded).digest('base64') !== item.integrity)
    throw Error('Package integrity mismatch.')
  // Keep JS files only in memory. Never create archive paths or follow links.
  const archive = extract(),
    files: Record<string, string> = {}
  archive.end(gunzipSync(downloaded, { maxOutputLength: 6000000 }))
  let count = 0
  for await (const entry of archive) {
    if (++count > 500) throw Error('Package has too many entries.')
    const path = entry.header.name.replace(/^package\//, '')
    const data: Buffer[] = []
    for await (const bytes of entry) data.push(Buffer.from(bytes as Uint8Array))
    if (
      entry.header.type !== 'file' ||
      !/^([\w.-]+\/)*[\w.-]+$/.test(path) ||
      path.split('/').includes('..') ||
      !(/\.[cm]?js$/.test(path) || path === 'package.json')
    )
      continue
    files['node_modules/' + name + '/' + path] = Buffer.concat(data).toString('utf8')
  }
  const root = 'node_modules/' + name + '/'
  const meta = JSON.parse(files[root + 'package.json'])
  if (
    meta.name !== name ||
    meta.version !== item.version ||
    (meta.exports && (!rootEntry || meta.exports?.['.']?.import !== './' + rootEntry)) ||
    meta.scripts?.install ||
    meta.scripts?.postinstall ||
    meta.scripts?.preinstall
  )
    throw Error('Package needs an unsupported installation or export map.')
  const entry = String(meta.exports ? rootEntry : meta.main || 'index.js').replace(/^\.\//, '')
  if (rootEntry && entry !== rootEntry) throw Error('Entry mismatch.')
  if (!files[root + entry]) throw Error('Missing JS entry point.')
  files[root + '__entry'] = root + entry
  return files
}
