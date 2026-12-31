import ts from 'typescript'
import { posix } from 'node:path'
import type { Snapshot } from '../engine/adapters/contract.ts'
import { preparePackage } from './packages.ts'
export type Reader = (path: string) => Promise<string>
export async function snapshot(path: string, read: Reader, allow: string[] = []): Promise<Snapshot> {
  const files: Record<string, string> = Object.create(null)
  let attempts = 0,
    size = 0,
    packages = 0
  async function load(name: string, depth: number): Promise<boolean> {
    if (Object.hasOwn(files, name)) return true
    if (depth > 3 || ++attempts > 30 || name.startsWith('/') || name.split('/').includes('..'))
      return false
    let text
    try {
      text = await read(name)
    } catch {
      return false
    }
    if (text.length > 240000 || size + text.length > 1000000) return false
    size += text.length
    files[name] = text
    for (const { fileName: id } of ts.preProcessFile(text, true, true).importedFiles) {
      if (id.startsWith('.')) {
        const p = posix.join(posix.dirname(name), id).replace(/\.jsx?$/, '')
        for (const target of [
          p + '.ts',
          p + '.tsx',
          p,
          p + '/index.ts',
          p + '.js',
          p + '.mts',
          p + '/index.tsx',
          p + '/index.js',
        ]) {
          if (await load(target, depth + 1)) break
        }
      } else if (allow.includes(id) && packages < 2 && !files['node_modules/' + id + '/__entry']) {
        packages++
        try {
          Object.assign(files, await preparePackage(id, await read('package-lock.json')))
        } catch {
          /* Missing modules are reported by the adapter, never substituted. */
        }
      }
    }
    return true
  }
  if (!(await load(path, 0))) throw Error('Source missing, inaccessible or over 240 KB.')
  return { path, files }
}
