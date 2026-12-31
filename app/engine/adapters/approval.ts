import ts from 'typescript'
import type { Scenario } from './scenarios.ts'
import type { Snapshot } from './contract.ts'
import { declaration, literalChoices } from './choices.ts'
import type { Atom } from '../types.ts'

type Field = { name: string; type: ts.TypeNode }
const role = /^(?:role|userRole|actorRole|approverRole|currentUserRole)$/
const actor = /^(?:userId|approverId|currentUserId|actorId)$/
const owner =
  /^(?:resource|expense|request|claim|invoice|payment|refund)?(?:OwnerId|SubmitterId)$|^(?:ownerId|employeeId|submittedBy|requesterId)$/
const dept =
  /^(?:department|userDepartment|actorDepartment|approverDepartment|userDepartmentId|departmentId)$/
const otherDept =
  /^(?:resource|expense|request|claim|invoice|payment|refund|owner|employee)Department(?:Id)?$/

// Resolve declarations inside the immutable snapshot only. A role is a
// literal from this project, never an invented user or a provider response.
function properties(t: ts.TypeNode, snapshot: Snapshot): Field[] | undefined {
  const target = declaration(t, snapshot)
  const type = target && ts.isTypeAliasDeclaration(target) ? target.type : (target ?? t)
  if (
    !ts.isTypeLiteralNode(type) &&
    !(ts.isInterfaceDeclaration(type) && !type.heritageClauses && !type.typeParameters)
  )
    return
  const fields: Field[] = []
  for (const m of type.members) {
    if (!ts.isPropertySignature(m) || !m.type || !ts.isIdentifier(m.name)) return
    fields.push({ name: m.name.text, type: m.type })
  }
  return fields
}
function isText(t: ts.TypeNode) {
  return (
    t.kind === ts.SyntaxKind.StringKeyword ||
    (ts.isUnionTypeNode(t) &&
      t.types.some((x) => x.kind === ts.SyntaxKind.StringKeyword) &&
      t.types.every(
        (x) => x.kind === ts.SyntaxKind.StringKeyword || x.kind === ts.SyntaxKind.UndefinedKeyword,
      ))
  )
}

export function approvalProbe(
  symbol: string,
  params: readonly ts.ParameterDeclaration[],
  snapshot: Snapshot,
): Scenario | undefined {
  if (
    !/^canApprove(?:Expense|Claim|Reimbursement|Payment|Invoice|Refund|PurchaseOrder)s?$/.test(symbol) ||
    !params.length ||
    params.length > 8
  )
    return
  const declared: Field[] = []
  for (const p of params) {
    if (!ts.isIdentifier(p.name) || p.dotDotDotToken || !p.type) return
    declared.push({ name: p.name.text, type: p.type })
  }
  const record = declared.length === 1 ? properties(declared[0].type, snapshot) : undefined
  const fields = record ?? declared
  const field = (pattern: RegExp) => fields.filter((f) => pattern.test(f.name))
  if (
    fields.length > 8 ||
    field(role).length !== 1 ||
    [actor, owner, dept, otherDept].some((pattern) => field(pattern).length > 1)
  )
    return
  const roles = literalChoices(field(role)[0].type, snapshot)
  if (!roles.length || roles.length > 10) return
  const own = !!field(owner).length,
    team = !!field(otherDept).length
  if (own !== !!field(actor).length || team !== !!field(dept).length || (!own && !team && !record))
    return
  // The two comparison flags range over synthetic, non-empty identities.
  // Do not fill unknown optional fields or substitute an opaque service.
  const values: string[] = []
  for (const f of fields) {
    const { name, type } = f
    if (!role.test(name) && !isText(type)) return
    const exp = role.test(name)
      ? 'role'
      : actor.test(name)
        ? '"person-a"'
        : owner.test(name)
          ? '(ownExpense?"person-a":"person-b")'
          : dept.test(name)
            ? '"unit-a"'
            : otherDept.test(name)
              ? '(sameDepartment?"unit-a":"unit-b")'
              : undefined
    if (!exp) return
    values.push((record ? JSON.stringify(name) + ':' : '') + exp)
  }
  const inputs: Record<string, Atom>[] = []
  for (const r of roles)
    for (const a of own ? [false, true] : [false])
      for (const b of team ? [true, false] : [false]) {
        const row: Record<string, Atom> = { role: r }
        if (own) row.ownExpense = a
        if (team) row.sameDepartment = b
        inputs.push(row)
      }
  const args = values.join(',')
  return {
    symbol,
    title:
      'Synthetic approval cases. Role values come from the declaration. People and departments are fictional. Only the helper result was checked.',
    inputs,
    probe:
      'function observe(' +
      Object.keys(inputs[0]).join(',') +
      '){return ' +
      symbol +
      '(' +
      (record ? '{' + args + '}' : args) +
      ')}',
  }
}
