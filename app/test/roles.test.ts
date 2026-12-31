import test from 'node:test'
import assert from 'node:assert/strict'
import { mapFile } from '../engine/adapters/catalog.ts'
import { typescript } from '../engine/adapters/typescript.ts'
import { enforce } from '../engine/enforce.ts'
import { answerQuestion, businessView } from '../engine/briefs.ts'
import { createRule } from '../server/catalog.ts'
import { Store } from '../server/store.ts'
import type { Behavior, Catalog } from '../engine/catalog.ts'
const build = (items: Behavior[]): Catalog => ({
  sha: 'a'.repeat(40),
  branch: 'main',
  updated: 'time',
  scanned: items.map((x) => x.path),
  paths: items.map((x) => x.path),
  items,
  gaps: [],
})
const source = `
enum TeamRole { employee='EMPLOYEE', manager='MANAGER', finance='FINANCE' }
interface Request { role:TeamRole; userId:string; department?:string; resourceOwnerId?:string; resourceDepartment?:string }
export function canApproveExpense(context:Request):boolean {
 if(context.userId===context.resourceOwnerId)return false
 return context.role===TeamRole.finance||context.role===TeamRole.manager&&context.department===context.resourceDepartment
}`
const snap = (source: string, path = 'src/approval.ts') => ({ path, files: { [path]: source } })
test('show distinct approval conditions using the actual role type and pin just the selected context', async () => {
  const base = snap(source)
  const item = (await mapFile(base))[0]
  assert.equal(item.examples.length, 12)
  assert.ok(item.approval)
  const map = build([item])
  const ans = answerQuestion(map, 'Can a manager approve an expense?')
  assert.equal(ans.tier, 'Tested')
  const checks = ans.checks!
  assert.equal(checks[0].rows.length, 4)
  assert.equal(checks[0].rows.filter((r) => r.value).length, 1)
  assert.match(checks[0].label, /manager/i)
  assert.equal(businessView(map).featured[0].item, item)
  const selected = checks[0].rows.find((r) => r.value)!
  const db = new Store(':memory:'),
    s = db.load('k', 'project')
  createRule(
    s,
    map,
    { sha: map.sha, index: 0, example: item.examples.indexOf(selected), reason: 'Allow this claim' },
    'Alice',
    true,
  )
  assert.equal(s.rules[0].points.length, 1)
  const head = snap(source.replace('TeamRole.manager&&', 'TeamRole.employee&&'))
  const scan = await typescript.scan({
    base,
    head,
    watch: [item.name],
    scenarios: [s.rules[0].fixture!],
  })
  assert.equal(enforce('', s.rules, scan.comparisons[0].runner)[0].failed, 1)
  db.db.close()
})
test('keep client and server decisions distinct, and refuse unsupported role, action and qualifiers', async () => {
  const syntax =
    "type Role='employee'|'manager'; export function canApproveExpense(userRole:Role,userId:string,expenseOwnerId:string){return userRole==='manager'&&userId!==expenseOwnerId}"
  const front = (await mapFile(snap(syntax, 'ui/decision.ts')))[0]
  const back = (
    await mapFile(
      snap(syntax.replace("userRole==='manager'", "userRole==='employee'"), 'server/decision.ts'),
    )
  )[0]
  const map = build([front, back])
  const a = answerQuestion(map, 'Can a manager approve expenses?')
  assert.equal(a.checks?.length, 2)
  assert.deepEqual(
    a.checks?.map((c) => c.rows.filter((x) => x.value === true).length),
    [1, 0],
  )
  for (const q of [
    'Can a manager approve an expense above 25?',
    'Can a buyer approve an expense?',
    'Can a manager approve a refund?',
  ])
    assert.equal(answerQuestion(map, q).tier, 'Not checked')
})
test('do not fake a missing decision service or misname a string probe as a checked policy', async () => {
  for (const text of [
    'export function canApproveExpense(role:string,userId:string){return true}',
    "export function canApproveExpense(role:'manager'|'employee',client:Provider){return client.decide(role)}",
    "export function canApproveExpense(role:'manager'|'employee',amount:number){return amount>0}",
    "export function canApproveExpense(role:'manager'|'employee',owner:boolean){return 10}",
  ]) {
    const item = (await mapFile(snap(text)))[0]
    assert.equal(item.approval, undefined)
    assert.equal(answerQuestion(build([item]), 'Can a manager approve an expense?').tier, 'Not checked')
  }
})

test('allow plain ownership and department questions only on the contexts actually exercised', async () => {
  const map = build(await mapFile(snap(source)))
  const mine = answerQuestion(map, 'Can a manager approve their own expense?')
  assert.deepEqual(
    mine.checks?.[0].rows.map((r) => r.value),
    [false, false],
  )
  const colleague = answerQuestion(map, 'Can a manager approve an expense in another department?')
  assert.ok(colleague.checks?.[0].rows.every((r) => r.input.sameDepartment === false))
  const who = answerQuestion(map, 'Who can approve an expense?')
  assert.ok(who.checks?.length)
  assert.match(who.text, /simulated/i)
  assert.equal(
    answerQuestion(map, 'Can a manager approve an expense from last year?').tier,
    'Not checked',
  )
})
