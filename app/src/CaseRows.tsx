import { BookPlus } from 'lucide-react'
import { testStep, type Behavior, type Example } from '../engine/catalog.ts'
import { caseLabel, otherConditions } from '../engine/case-labels.ts'
import { shownValue } from '../engine/briefs.ts'
import { commitments } from '../engine/commitments.ts'
import type { Rule } from '../engine/rules.ts'
import { Commitments } from './Commitments.tsx'

export function CaseRows({
  item,
  rows,
  protect,
  id,
  rules,
}: {
  item: Behavior
  rows: Example[]
  protect: (row: Example) => void
  id: string
  rules: Rule[]
}) {
  const conditions = rows.map((row) => otherConditions(item, row))
  const common = conditions.every((c) => c === conditions[0]) && conditions[0]
  return (
    <div className="caseRows">
      {rows.map((row, index) => {
        const step = testStep(item, row)
        const label = caseLabel(item, row)
        const matches = commitments(item, rules, { point: row })
        return (
          <div className="caseLine" key={JSON.stringify(row.input)}>
            <div className="caseName">
              <b>{label.input}</b>
              {!common && conditions[index] && <small>{conditions[index]}</small>}
              {step && (
                <small>
                  Case {step.step} · <span>{step.path.split('/').at(-1)}, </span>line {step.line}
                </small>
              )}
            </div>
            <span className="caseOutput">
              <small>{label.output}</small>
              <b>{item.approval ? (row.value ? 'Yes' : 'No') : shownValue(item, row)}</b>
            </span>
            {!matches.some((m) => !m.rule.limit) && (
              <button
                type="button"
                className="secondary"
                onClick={() => protect(row)}
                aria-label={'Make a rule for ' + label.input + (step ? ' · case ' + step.step : '')}
              >
                <BookPlus />
                Make a rule
              </button>
            )}
            <Commitments matches={matches} id={id} />
          </div>
        )
      })}
      {common && (
        <p className="caseContext">
          {rows.length === 1 ? 'Also recorded' : 'In each example'} · {common}
        </p>
      )}
    </div>
  )
}
