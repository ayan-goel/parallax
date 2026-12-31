import type { Plan } from './agent/plan.ts'
import type { Space } from './review.ts'
import type { Violation } from './rules.ts'

export const repository = 'PraveenMarappan/Lend-Easy'
export const revision = 'a976563bbab3f4d698e6ff88c789b66d1d1428de'
export const file = 'src/pages/EmiCalculator.tsx'
export const question = 'What is the monthly payment on 100,000 at 8% for 5 years?'
// The displayed edit and the code applied to the temporary copy use the same constants.
export const originalRate = 'const R = annualRate / 12 / 100;'
export const roundedRate = 'const R = Number((annualRate / 12).toFixed(2)) / 100;'

type Tested = { plan: Plan; outcome: { value: number; checks: string[] } }
export type Tour = { id: string; version: number } & (
  | { stage: 'ask' }
  | { stage: 'review'; plan: Plan }
  | ({ stage: 'tested' } & Tested)
  | ({ stage: 'saved'; space: Space } & Tested)
  | ({ stage: 'changed' | 'restored'; space: Space; check: Violation } & Tested)
)
