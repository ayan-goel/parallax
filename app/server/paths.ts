import ts from 'typescript'
import type { Reader } from './snapshot.ts'

// Decode only root-relative path data. Never load tsconfig through a project
// service, resolve an extends chain, or run compiler plugins from a repository.
export async function localAliases(read: Reader) {
  const roots = new Map<string, string>()
  try {
    const raw = await read('tsconfig.json')
    if (raw.length > 32000) return roots
    const { config, error } = ts.parseConfigFileTextToJson('tsconfig.json', raw)
    const o = config?.compilerOptions
    if (error || !o || config.extends || (o.baseUrl !== undefined && !['.', './'].includes(o.baseUrl)))
      return roots
    const bindings = Object.entries(o.paths ?? {})
    if (
      !bindings.length ||
      bindings.length > 3 ||
      !bindings.every(([symbol]) => /^[@~#]\/\*$/.test(symbol))
    )
      return roots
    for (const [symbol, entries] of bindings) {
      if (!Array.isArray(entries) || entries.length !== 1 || typeof entries[0] !== 'string') continue
      const prefix = entries[0].replace(/^\.\//, '')
      if (!/^(?:[\w-]+\/){0,4}\*$/.test(prefix) || prefix.includes('node_modules')) continue
      roots.set(symbol.slice(0, -1), prefix.slice(0, -1))
    }
  } catch {
    /* Missing and unsupported config leave the import unresolved. */
  }
  return roots
}
