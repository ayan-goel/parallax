import { readable, title, type Behavior, type Example } from './catalog.ts'

export type DecisionExamples = { item: Behavior; rows: Example[]; label: string; allRoles?: boolean }
export function contextLabel(input: Example['input']) {
  const words = [title(String(input.role))]
  if (typeof input.ownExpense === 'boolean')
    words.push(input.ownExpense ? 'own request' : 'another person’s request')
  if (typeof input.sameDepartment === 'boolean')
    words.push(input.sameDepartment ? 'same department' : 'different departments')
  return words.join(' · ')
}
export function approvalSummary(item: Behavior) {
  const target = readable(item.name).replace('can approve ', '').replace(/s$/, '')
  const values = [...new Set(item.examples.map((x) => String(x.input.role).toLowerCase()))]
  const role = values.includes('manager') ? 'manager' : values[0]
  const rows = item.examples.filter((x) => String(x.input.role).toLowerCase() === role)
  const summary = roleText(role, rows)
  return {
    heading: title(target) + ' approvals',
    summary,
    question:
      'Can ' +
      (/^[aeiou]/.test(role) ? 'an ' : 'a ') +
      role +
      ' approve ' +
      (/^[aeiou]/.test(target) ? 'an ' : 'a ') +
      target +
      '?',
  }
}
function roleText(role: string, rows: Example[]) {
  const yes = rows.filter((r) => r.value === true).length
  return (
    'The check returned yes in ' +
    yes +
    ' of ' +
    rows.length +
    ' simulated ' +
    role +
    ' ' +
    (rows.length === 1 ? 'case.' : 'cases.')
  )
}
export function decisionAnswer(items: Behavior[], q: string) {
  const request =
    /^(?:who can|can (?:a |an |the )?([a-z]+)) approve (?:(their own)|(?:a|an|the))? ?(expense|claim|reimbursement|invoice|refund|payment|purchase order)s?(?: in (the same|another|a different) department)?$/.exec(
      q,
    )
  if (!request) return
  const [, role, own, target, team] = request
  if (!role && (own || team)) return
  const matches = items.filter((i) => readable(i.name).replace(/s$/, '') === 'can approve ' + target)
  const checks: DecisionExamples[] = []
  for (const item of matches) {
    if (!item.approval || item.gap) continue
    const rows = item.examples.filter(
      (r) =>
        (!role || String(r.input.role).toLowerCase() === role) &&
        (!own || r.input.ownExpense === true) &&
        (!team || r.input.sameDepartment === (team === 'the same')),
    )
    if (!rows.length) continue
    const yes = [
      ...new Set(rows.filter((r) => r.value === true).map((x) => title(String(x.input.role)))),
    ]
    const label = role
      ? roleText(role, rows)
      : yes.length
        ? 'Roles with a yes in at least one simulated case include ' + yes.join(', ') + '.'
        : 'No simulated case returned yes.'
    checks.push({ item, rows, label, allRoles: !role })
  }
  if (!checks.length) return
  const agree = checks.every((c) => c.label === checks[0].label)
  const allowed = checks[0].rows.filter((x) => x.value === true)
  const sameExamples = checks.every((c) => JSON.stringify(c.rows) === JSON.stringify(checks[0].rows))
  const sole = allowed[0]
  const precise =
    role &&
    sameExamples &&
    allowed.length === 1 &&
    checks[0].rows.length === 4 &&
    sole.input.sameDepartment === true &&
    sole.input.ownExpense === false
  const summary =
    role && agree && allowed.length === 0
      ? 'Every simulated ' + role + ' case returned no' + (own ? ' for their own ' + target : '') + '.'
      : precise
        ? 'In these examples, the ' +
          role +
          ' could approve only someone else’s request in the same department.'
        : checks.length === 1
          ? checks[0].label
          : agree && role
            ? checks.length +
              ' checks, each with a yes in ' +
              checks[0].rows.filter((r) => r.value).length +
              ' of ' +
              checks[0].rows.length +
              ' simulated ' +
              role +
              ' cases.'
            : 'These ' + target + ' checks were tested separately with simulated inputs.'
  return {
    tier: 'Tested',
    checks,
    item: checks.length === 1 ? checks[0].item : undefined,
    text: summary,
    note:
      'The people and departments are fictional. Each result covers one helper. Other application checks and real access remain unverified.' +
      (matches.length > checks.length
        ? ' Some matching functions could not be checked for this role.'
        : ''),
  }
}
