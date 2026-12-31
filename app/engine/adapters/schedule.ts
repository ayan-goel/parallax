import ts from 'typescript'
import type { Recipe } from './forms.ts'
import type { Snapshot } from './contract.ts'
import type { Controls } from '../trials.ts'
import type { Atom } from '../types.ts'
import { literalChoices } from './choices.ts'
import { conventions } from './percent.ts'

// A growing payment schedule cannot be stored as one portable row.
// Run the real schedule only for short terms and read named scalar outputs.
// Missing outputs, accessors and unstable projections must leave a gap.
export function schedule(
  snapshot: Snapshot,
  symbol: string,
  fn: ts.FunctionLikeDeclaration,
): Recipe | undefined {
  if (
    !fn.body ||
    !ts.isBlock(fn.body) ||
    fn.parameters.length > 6 ||
    !/(?:emi|payment|loan|mortgage)$/i.test(symbol)
  )
    return
  const returns = fn.body.statements.filter(ts.isReturnStatement)
  const result = returns[0]?.expression
  if (returns.length !== 1 || !result || !ts.isObjectLiteralExpression(result)) return
  const keys = result.properties.map((p) => p.name?.getText())
  if (!keys.some((k) => k === 'schedule' || k === 'amortizationSchedule')) return
  const output = keys.filter(
    (k) => k && /^(?:emi|monthlyEmi|monthlyEMI|monthlyPayment|totalPayment|totalInterest)$/.test(k),
  )
  if (!output.length) return
  const controls: Controls = {}
  for (const p of fn.parameters) {
    if (
      !p.type ||
      !ts.isIdentifier(p.name) ||
      p.questionToken ||
      p.dotDotDotToken ||
      !/^\w+$/.test(p.name.text)
    )
      return
    const name = p.name.text
    if (
      p.type.kind === ts.SyntaxKind.NumberKeyword &&
      /^(?:loanAmount|principal|amount|annualRate|interestRate|rate|tenure|months|years|tenureMonths|tenureYears)$/.test(
        name,
      )
    )
      controls[name] = 'number'
    else if (name === 'startDate' && p.type.kind === ts.SyntaxKind.StringKeyword) controls[name] = 'date'
    else if (['tenureType', 'tenureUnit'].includes(name)) {
      const choices = literalChoices(p.type, snapshot)
      if (choices.length !== 2 || !choices.includes('months') || !choices.includes('years')) return
      controls[name] = choices
    } else return
  }
  const names = Object.keys(controls)
  if (!names.some((k) => /^(?:months|years|tenure|tenureYears|tenureMonths)$/.test(k))) return
  const inputs = [1, 2].map((i) => {
    const row: Record<string, Atom> = {}
    for (const name of names)
      row[name] =
        controls[name] === 'date'
          ? '2026-01-01'
          : controls[name] !== 'number'
            ? 'months'
            : /^(?:tenure|months|years|tenureYears|tenureMonths)$/.test(name)
              ? i * 2
              : /rate/i.test(name)
                ? i * 5
                : i * 10000
    return row
  })
  const args = names.map((_, i) => 'v' + i).join(',')
  const probe =
    'function observe(' +
    args +
    '){const value=' +
    symbol +
    '(' +
    args +
    ');const out={};for(const key of ' +
    JSON.stringify(output) +
    '){const d=Object.getOwnPropertyDescriptor(value,key);if(!d||typeof d.value!=="number")throw Error("Missing total");out[key]=d.value}return out}'
  return {
    source: snapshot,
    controls,
    ...conventions(fn.body, names),
    fixture: {
      symbol,
      recipe: 'schedule',
      probe,
      inputs,
      title:
        'Only ' +
        output.join(', ') +
        ' were recorded. The repayment schedule itself remains unchecked. Generated date examples use January 1, 2026 when a start date is required.',
    },
  }
}
