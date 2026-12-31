import { useState } from 'react'
import { title, type Behavior, type Example } from '../engine/catalog.ts'
import { type DecisionExamples } from '../engine/decisions.ts'
import type { Rule } from '../engine/rules.ts'
import { CaseRows } from './CaseRows.tsx'
import { Proof } from './Evidence.tsx'

export function DecisionCases({
  checks,
  id,
  rules,
  protect,
}: {
  checks: DecisionExamples[]
  id: string
  rules: Rule[]
  protect: (item: Behavior, x: Example) => void
}) {
  return (
    <div>
      {checks.map(({ item, rows, label, allRoles }) => (
        <div className="approvalSource" key={item.path + '#' + item.name}>
          <b>{item.path}</b>
          {checks.length > 1 && <p>{label}</p>}
          {allRoles ? (
            <ApprovalPicker item={item} id={id} rules={rules} protect={(row) => protect(item, row)} />
          ) : (
            <CaseRows
              item={item}
              rows={rows}
              id={id}
              rules={rules}
              protect={(row) => protect(item, row)}
            />
          )}
          <Proof item={item} />
        </div>
      ))}
    </div>
  )
}
export function ApprovalPicker({
  item,
  id,
  rules,
  protect,
}: {
  item: Behavior
  id: string
  rules: Rule[]
  protect: (row: Example) => void
}) {
  const roles = [...new Set(item.examples.map((x) => String(x.input.role)))]
  const [role, set] = useState(roles.find((r) => r.toLowerCase() === 'manager') ?? roles[0])
  const rows = item.examples.filter((x) => x.input.role === role)
  return (
    <>
      <p>
        These checks used fictional people and departments. The role names came from the repository. No
        real approval was requested.
      </p>
      <label>
        Whose role should we check?
        <select value={role} onChange={(e) => set(e.target.value)}>
          {roles.map((r) => (
            <option key={r} value={r}>
              {title(r)}
            </option>
          ))}
        </select>
      </label>
      <CaseRows item={item} rows={rows} id={id} rules={rules} protect={protect} />
    </>
  )
}
