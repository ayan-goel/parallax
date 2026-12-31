import type { Scenario } from './scenarios.ts'
// Adapters describe evidence. Decisions, rule identity and presentation never
// depend on parser nodes, file extensions or the language's execution strategy.
import type { Pair, Result, Atom } from '../types.ts'
export type Evidence = 'proven' | 'tested' | 'unchecked'
export type Finding = {
  language: string
  path: string
  symbol: string
  line: number
  reached?: number
  via?: string
  tier: Evidence
  reason: string
}
export type Snapshot = {
  bindings?: Record<string, string>
  path: string
  files: Record<string, string>
  localPackages?: string[]
}
export type Job = {
  baseline?: boolean
  base: Snapshot
  head: Snapshot
  watch?: string[]
  scenarios?: Scenario[]
}
export type Executable = {
  language: string
  symbol: string
  defaultExport?: boolean
  bigints?: number[]
  numericSource?: string
  artifact: string
  parameters: string[]
  dependencies: string[]
  dates?: number[]
  isolated?: boolean
  reachedSteps?: number[]
  fixture?: Scenario
  probe?: boolean
  traced?: boolean
}
export type Comparison = Pair & {
  contexts?: Record<string, Record<string, Atom> | undefined>
  path: string
  result: Result
  runner?: Executable
}
export type Scan = { findings: Finding[]; comparisons: Comparison[]; gaps: string[] }
export interface Adapter {
  language: string
  scan: (job: Job) => Promise<Scan>
  execute: (target: Executable, inputs: Atom[][]) => Atom[]
}
