import ts from '/parallax/node_modules/typescript/lib/typescript.js'

// Only the operand under observation can supply an output. Keep its source
// position for the evaluator, never its matcher or the right-hand oracle.
export function generate(source, path, question, vary, profiler = false) {
  const tree = ts.createSourceFile(path, source, ts.ScriptTarget.Latest, true)
  const edits = []
  const put = (n, s) => edits.push([n.getStart(tree), n.end, s])
  const amount = question.match(/\b(\d+(?:\.\d+)?) (GBP|USD|CAD|EUR|INR|TND|LKR|JPY)\b/)
  const adjustment = question.match(/(?:adjustment|rounding) (?:of )?(minus |-)?(\d+(?:\.\d+)?)/i)
  const line = /\bone[- ]line\b/i.test(question)
  function visit(n) {
    if (ts.isExpressionStatement(n)) {
      let probe
      let x = n.expression
      if (ts.isAwaitExpression(x)) x = x.expression
      if (ts.isCallExpression(x)) {
        const fn = x.expression.getText(tree)
        if (/^assert(?:\.(?:strictEqual|deepStrictEqual|equal|deepEqual|ok))?$/.test(fn))
          probe = x.arguments[0]
        let base = x
        while (ts.isCallExpression(base) || ts.isPropertyAccessExpression(base)) {
          if (ts.isCallExpression(base) && base.expression.getText(tree) === 'expect') {
            probe = base.arguments[0]
            break
          }
          base = base.expression
        }
      }
      if (probe && !ts.isArrowFunction(probe) && !ts.isFunctionExpression(probe)) {
        const expr = probe.getText(tree)
        if (!/\.rejects\b|\.resolves\b|\.toThrow/.test(n.getText(tree))) {
          const at = tree.getLineAndCharacterOfPosition(probe.getStart(tree)).line + 1
          put(n, '__studyObserve(' + at + ', (' + expr + '));')
        }
        return
      }
    }
    if (vary && amount && ts.isPropertyAssignment(n)) {
      const name = n.name
        .getText(tree)
        .replace(/['"_-]/g, '')
        .toLowerCase()
      const val = n.initializer
      const num = Number(amount[1])
      // Generate a new scenario only by narrowing an existing test setup.
      // No business object, recipient, fake result or service is synthesized.
      if (line && /^(lines|items|invoicelines)$/.test(name) && ts.isArrayLiteralExpression(val)) {
        const matched = val.elements.filter(
          (x) => ts.isObjectLiteralExpression(x) && x.getText(tree).includes(amount[1]),
        )
        if (matched.length === 1) {
          const fields = matched[0].properties.filter(
            (p) => !/^(tax|discount)/i.test(p.name?.getText(tree) ?? ''),
          )
          put(val, '[{' + fields.map((p) => p.getText(tree)).join(',') + '}]')
          return
        }
      }
      if (
        /\b(salary|payroll)\b/i.test(question) &&
        /(?:grosspay|salary|ctc)(?:minor|pence|cents)?$/.test(name) &&
        ts.isNumericLiteral(val)
      ) {
        put(val, String(num * (/pence|cents|minor/.test(name) ? 100 : 1)))
        return
      }
      if (
        /\b(salary|payroll)\b/i.test(question) &&
        /contribution|sacrifice|deduction|relief/.test(name) &&
        ts.isNumericLiteral(val)
      ) {
        put(val, '0')
        return
      }
      if (
        /\b(order|quote)\b/i.test(question) &&
        /^(unitprice|price|cost)(minor|cents|pence)?$/.test(name) &&
        ts.isNumericLiteral(val)
      ) {
        put(val, String(num * (/minor|pence|cents/.test(name) ? 100 : 1)))
        return
      }
      if (adjustment) {
        const delta = (adjustment[1] ? -1 : 1) * Number(adjustment[2])
        if (/^currency(code)?$/.test(name) && ts.isStringLiteralLike(val))
          put(val, JSON.stringify(amount[2]))
        if (/^rounding(amount|adjustment|difference)$/.test(name)) put(val, String(delta))
        if (/^total$/.test(name) && ts.isNumericLiteral(val)) put(val, String(num))
        if (/^(subtotal|price|unitprice)$/.test(name) && ts.isNumericLiteral(val))
          put(val, String(Math.round((num - delta) * 100) / 100))
        if (/^(quantity|qty)$/.test(name) && ts.isNumericLiteral(val)) put(val, '1')
        if (/^(taxamount|percent)$/.test(name) && ts.isNumericLiteral(val)) put(val, '0')
        return
      }
    }
    ts.forEachChild(n, visit)
  }
  visit(tree)
  let body = source
  for (const [start, end, text] of edits.sort((a, b) => b[0] - a[0]))
    body = body.slice(0, start) + text + body.slice(end)
  const imp = /^import\s/m.test(body)
    ? 'import {appendFileSync as __studyAppend} from "node:fs";'
    : 'const __studyAppend=require("node:fs").appendFileSync;'
  const capture = `
function __studyObserve(line,x){
 try{
   const v=JSON.stringify([line,x],(_,a)=>typeof a==="bigint"?{bigint:String(a)}:a)
   if(v.length<12000 && x!==undefined && x!==null && typeof x!=="function" && typeof x?.then!=="function")
     __studyAppend("/tmp/observed.jsonl",v+"\\n")
 }catch{}
 return x
}
`
  if (!profiler) return imp + capture + body
  // Some test workers skip process-exit coverage. The in-process counter
  // attributes executed functions since the previous observed operand.
  const useImport = /^import\s/m.test(body)
  const setup =
    (useImport
      ? 'import {Session as __CoverageSession} from "node:inspector";'
      : 'const {Session:__CoverageSession}=require("node:inspector");') +
    `
const __session=new __CoverageSession()
__session.connect()
__session.post('Profiler.enable')
__session.post('Profiler.startPreciseCoverage',{callCount:true,detailed:false})
let __samples = 0
function __mark(line){
 if (++__samples>100) return
 __session.post('Profiler.takePreciseCoverage',(err,r)=>{
  if(err||!r)return
  const seen={}
  for(const m of r.result) {
    if (!m.url || m.url.includes('node_modules') || !(/\\/study\\//.test(m.url) || m.url.startsWith('/src/')))continue
    const names=m.functions.filter(f=>f.ranges[0]?.count>0).map(f=>f.functionName).filter(Boolean)
    if(names.length)seen[m.url.split('/study/').pop()]=names.slice(0,80)
  }
  __studyAppend('/tmp/paths.jsonl',JSON.stringify([line,seen])+'\\n')
 })
}
`
  return imp + setup + capture.replace('try{', '__mark(line);try{') + body
}
