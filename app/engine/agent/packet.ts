import ts from 'typescript'
import { inventory } from '../adapters/typescript.ts'
import { originLabel, readable } from '../catalog.ts'
import { safeName } from './plan.ts'
export type Target = { path: string; symbol: string; line: number }
export type Packet = { targets: Target[]; sources: { path: string; source: string }[] }
import { terms } from './eligible.ts'
export { eligibleQuestion } from './eligible.ts'
const excluded =
  /(?:^|\/)(?:node_modules|dist|build|\.git|vendor|fixtures?|coverage)(?:\/|$)|\.d\.ts$|\.min\.|(?:secret|password|credential|api[-_]?key|private[-_]?key|\.env\b)/i
const words = (s: string) =>
  readable(s.replaceAll('/', ' '))
    .split(/[^a-z0-9]+/)
    .filter((k) => k.length > 2)
export function rank(path: string, source: string, q: string) {
  const subject = words(q)
  const labels = words(path)
  const text = source.slice(0, 45000)
  let score = labels.reduce((sum, t) => sum + (subject.includes(t) ? 12 : terms.test(t) ? 4 : 0), 0)
  score +=
    /\b(?:function|const|class)\s+(?:canApprove|approveExpense|calculate|compute|calc|getMonthly|incomeTax|tax|emi|monthly)/i.test(
      text,
    )
      ? 16
      : 0
  score += subject.filter((t) => t.length > 3 && text.toLowerCase().includes(t)).length * 2
  return score + (path.endsWith('.ts') ? 1 : 0)
}
export function eligiblePath(path: string) {
  return (
    !originLabel(path) &&
    !excluded.test(path) &&
    path.length <= 240 &&
    /^[\w.\-\/()[\]@]+\.[cm]?tsx?$/.test(path) &&
    !path.split('/').includes('..')
  )
}
// Do not forward comments, environment files or long strings to the
// planner. The compiler always receives the original pinned bytes.
function excerpt(file: ts.SourceFile) {
  const print = ts.createPrinter({ removeComments: true })
  return print
    .printFile(file)
    .replace(/(["'`])[^\n]{160,}?\1/g, '"[string omitted]"')
    .replace(/\n\s+/g, '\n')
    .slice(0, 14000)
}
export function packet(files: Record<string, string>, q: string): Packet {
  const targets: Target[] = [],
    sources: Packet['sources'] = []
  let budget = 54500
  const selected = Object.entries(files)
    .filter(([p, s]) => eligiblePath(p) && s && s.length <= 120000)
    .sort(([a, x], [b, y]) => rank(b, y, q) - rank(a, x, q) || a.localeCompare(b))
    .slice(0, 16)
  for (const [path, text] of selected) {
    if (budget < 400 || targets.length >= 130) break
    try {
      const index = inventory(path, text)
      const source = excerpt(ts.createSourceFile(path, text, ts.ScriptTarget.ES2022, true)).slice(
        0,
        budget,
      )
      if (!source) continue
      budget -= source.length
      sources.push({ path, source })
      for (const f of index.values()) {
        const parts = f.symbol.split('.')
        if (
          parts.length > 2 ||
          !parts.every(safeName) ||
          parts.some((k) => k === 'callback' || k === 'constructor') ||
          !source.includes(parts.at(-1)!) ||
          f.dynamicStep ||
          f.generator ||
          f.defaultExport
        )
          continue
        targets.push({ path, symbol: f.symbol, line: f.line })
        if (targets.length >= 130) break
      }
    } catch {
      /* Unsupported files cannot yield a target. */
    }
  }
  return { targets, sources }
}
