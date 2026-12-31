import test from 'node:test'
import assert from 'node:assert/strict'
import { mapFile, replayPoint } from '../engine/adapters/catalog.ts'
import { typescript } from '../engine/adapters/typescript.ts'
import { enforce } from '../engine/enforce.ts'
import { runAsAsked } from '../engine/questions.ts'
import { Store } from '../server/store.ts'
import { createRule } from '../server/catalog.ts'
import { health } from '../engine/health.ts'
import type { Behavior, Catalog } from '../engine/catalog.ts'
const calc = `import {useState} from 'react'
export const Checkout=()=>{
 const [loanAmount,writeAmount]=useState<string>('')
 const [interestRate,setRate]=useState<string>('')
 const [loanTenure,setTerm]=useState<number>(1)
 const [emi,setEmi]=useState<number|null>(null)
 const calculateEMI=()=>{
  const p=Number(loanAmount)
  const r=Number(interestRate)/12/100
  const n=loanTenure*12
  if(typeof loanAmount!=='string'||!p)return
  setEmi(p/n+p*r)
 }
 return <form/>
}`
const path = 'src/view.tsx'
const snap = (text = calc) => ({ path, files: { [path]: text } })
const catalog = (items: Behavior[]): Catalog => ({
  items,
  sha: 'x'.repeat(40),
  branch: 'main',
  paths: [path],
  scanned: [path],
  updated: 'now',
  gaps: [],
})
test('replay an original calculation with explicit simulated field types, capture one write, and enforce it later', async () => {
  const base = snap()
  const map = catalog(await mapFile(base))
  const item = map.items.find((i) => i.name === 'Checkout.calculateEMI')!
  assert.ok(item.assumptions, item.gap)
  assert.ok(!item.facts.length)
  const ans = await runAsAsked(
    map,
    'How much is the EMI on 120000 at 6% for 10 years?',
    async (i, input) => (await replayPoint(base, i, input))!,
  )
  assert.equal(ans?.rows[0].value, 1600)
  const db = new Store(':memory:'),
    s = db.load('k', 'x')
  createRule(
    s,
    map,
    { index: map.items.indexOf(item), example: 0, sha: map.sha, reason: 'Keep this simulated payment' },
    'You',
    true,
    ans!.rows[0],
  )
  const rule = s.rules[0]
  assert.ok(rule.fixture)
  const head = snap(calc.replace('p/n+p*r', 'p/n+p*r+1'))
  const selected = await mapFile(
    head,
    {},
    [rule.fixture!],
    [{ name: item.name, input: rule.points[0].input }],
  )
  assert.equal(health(catalog(selected), rule).status, 'Broken')
  const scan = await typescript.scan({ base, head, watch: [item.name], scenarios: [rule.fixture!] })
  const runner = scan.comparisons.find((c) => c.result.name === item.name)?.runner
  assert.ok(runner)
  assert.equal(enforce('', s.rules, runner)[0].failed, 1)
  const altered = snap(calc.replace("useState<string>('')", 'useState<number>(0)'))
  const drift = await typescript.scan({
    base,
    head: altered,
    watch: [item.name],
    scenarios: [rule.fixture!],
  })
  assert.ok(!drift.comparisons.some((c) => c.result.name === item.name))
  db.db.close()
})
test('do not project unbound, missing, repeated, or deferred state effects', async () => {
  for (const broken of [
    calc.replace('p/n+p*r', 'outside(p)'),
    calc.replace('setEmi(p/n+p*r)', 'setEmi(p);setEmi(n)'),
    calc.replace('setEmi(p/n+p*r)', 'return p/n'),
    calc.replace('const calculateEMI=', 'const calculateEMI=async '),
    calc.replace("'react'", "'other'"),
  ]) {
    const item = (await mapFile(snap(broken))).find((i) => i.name.endsWith('calculateEMI'))!
    assert.equal(item.assumptions, undefined)
  }
})
test('a declared record is called with its original shape and result labels', async () => {
  const source = snap(`interface Loan { amount:number;annualRate:number;months:number }
 export function calculateEmi({amount,annualRate,months}:Loan){
 const rate=annualRate/12/100
 return {monthlyEmi:amount/months+amount*rate}
 }`)
  const map = catalog(await mapFile(source))
  const answer = await runAsAsked(
    map,
    'How much is the EMI on 120000 at 6% for 10 years?',
    async (item, input) => (await replayPoint(source, item, input))!,
  )
  assert.deepEqual(answer?.rows[0].value, { record: { monthlyEmi: 1600 } })
  assert.equal(answer?.choice.field, 'monthlyEmi')
})

test('form exports require a reader that can bind the current handler, even for one number', async () => {
  const { exportVersion } = await import('../engine/rules.ts')
  const base = snap()
  const map = catalog(await mapFile(base))
  const db = new Store(':memory:'),
    s = db.load('k', 'x')
  const index = map.items.findIndex((x) => x.name === 'Checkout.calculateEMI')
  createRule(
    s,
    map,
    { index, example: 0, sha: map.sha, reason: 'Keep the simulated result' },
    'Alice',
    true,
  )
  assert.equal(exportVersion(s.rules), 4)
  assert.equal(exportVersion([{ ...s.rules[0], fixture: undefined }]), 1)
  db.db.close()
})
test('follow a memoized calculation while keeping rate and term units visible', async () => {
  const module = `import {useState,useCallback} from 'react'
 function Quote(){
 const [principal,setP]=useState('1')
 const [interest,setI]=useState('2')
 const [tenure,setT]=useState('12')
 const [emi,setEmi]=useState(0)
 const calculateEMI=useCallback(()=>{
 const p=parseFloat(principal), r=parseFloat(interest)/12/100, n=parseFloat(tenure)
 const factor=Math.pow(1+r,n)
 setEmi(p*r*factor/(factor-1))
 },[principal,interest,tenure])
 return <span/>
 }`
  const base = snap(module)
  const m = catalog(await mapFile(base))
  const ans = await runAsAsked(
    m,
    'How much is the EMI on 100000 at 8% for 5 years?',
    async (item, input) => (await replayPoint(base, item, input))!,
  )
  assert.equal(ans?.rows[0].input.tenure, 60)
  assert.equal(Number(ans?.rows[0].value).toFixed(2), '2027.64')
  const noTerm = catalog(await mapFile(snap(module.replace('Math.pow(1+r,n)', 'n+r'))))
  assert.equal(
    await runAsAsked(noTerm, 'How much is the EMI on 100000 at 8% for 5 years?', async () => {
      throw Error('unexpected')
    }),
    undefined,
  )
})
test('an object-backed form shows each nonempty repayment option separately', async () => {
  const module = `import {useState} from 'react'
 interface Form{amount:string|number;term:string|number;rate:string|number;type:'repayment'|'interestOnly'|''}
 export function Page(){
 const [form,setForm]=useState<Form>({amount:'',term:'',rate:'',type:''})
 const [result,setResult]=useState({monthly:0,total:0})
 const calculateResult=()=>{
 const {amount,term,rate,type}=form
 const years=Number(term),principal=Number(amount), interestRate=Number(rate)/100
 const monthlyRate=interestRate/12
 const months=years*12
 const monthly=principal*monthlyRate+(type==='repayment'?principal/months:0)
 setResult({monthly,total:monthly*months})
 }
 return <span/>
 }`
  const base = snap(module)
  const m = catalog(await mapFile(base))
  const ans = await runAsAsked(
    m,
    'What is the monthly payment on 120000 at 5% for 10 years?',
    async (item, input) => (await replayPoint(base, item, input))!,
  )
  assert.equal(ans?.choice.field, 'monthly')
  assert.deepEqual(
    ans?.rows.map((r) => r.input.type),
    ['repayment', 'interestOnly'],
  )
  assert.deepEqual(
    ans?.rows.map((r) => typeof r.value === 'object' && 'record' in r.value && r.value.record.monthly),
    [1500, 500],
  )
})
test('bound a repayment schedule and project only a checked scalar, leaving the date explicit', async () => {
  const loan =
    snap(`export function calculateEMI(amount:number,interestRate:number,tenure:number,tenureUnit:'years'|'months',startDate:string){
 const periods=tenureUnit==='years'?tenure*12:tenure
 const r=interestRate/12/100
 const schedule=[]
 const start=new Date(startDate)
 for(let n=0;n<periods;n++){schedule.push({start,amount})}
 return {emi:amount/periods+amount*r,totalInterest:r*amount*periods,schedule}
 }`)
  const { runChoice, buildQuestion } = await import('../engine/questions.ts')
  const map = catalog(await mapFile(loan))
  const plan = buildQuestion(map, 'How much is the EMI on 120000 at 6% for 10 years?')[0]
  assert.deepEqual(plan.ask, ['startDate'])
  assert.equal(plan.input.tenureUnit, 'years')
  const result = await runChoice(plan, async (item, input) => (await replayPoint(loan, item, input))!, {
    startDate: '2026-02-01',
  })
  assert.deepEqual(result.rows[0].value, { record: { emi: 1600, totalInterest: 72000 } })
  assert.match(plan.item.assumptions ?? '', /schedule/i)
  for (const input of [
    { ...result.rows[0].input, tenure: 1200 },
    { ...result.rows[0].input, startDate: '2026-02-30' },
  ])
    await assert.rejects(
      () =>
        runChoice({ ...plan, input, ask: [] }, async () => {
          throw Error('should not run')
        }),
      /date|term/i,
    )
})

test('skip unbounded nested schedule grids without suppressing direct payment calls', async () => {
  const source = snap(`export function calculateEMI(amount:number){return amount/10}
 export function generateSchedule(loanAmount:number,loanTenureInYears:number){
 const schedule=[];const loanTenureInMonths=loanTenureInYears*12
 for(let month=0;month<loanTenureInMonths;month++){if(month>10)break;schedule.push({month,loanAmount})}
 return schedule}`)
  const data = await mapFile(source)
  assert.ok(data[0].count)
  assert.match(data[1].gap ?? '', /schedule|loop step/)
})
