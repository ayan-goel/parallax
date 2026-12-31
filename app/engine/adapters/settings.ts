import ts from 'typescript'
import type { Recipe } from './forms.ts'
import type { Snapshot } from './contract.ts'
import type { Scenario } from './scenarios.ts'
import type { Controls } from '../trials.ts'
import { declarationSlice } from './slice.ts'

// Only a literal financial setting qualifies. This never reads a browser.
// Retain the calculation verbatim, with a per-call string-valued test double.
export function setting(
  snapshot: Snapshot,
  file: ts.SourceFile,
  symbol: string,
  fn: ts.FunctionLikeDeclaration,
): Recipe | undefined {
  const [arg] = fn.parameters
  if (
    !fn.body ||
    fn.parameters.length !== 1 ||
    !ts.isIdentifier(arg.name) ||
    arg.initializer ||
    arg.dotDotDotToken
  )
    return
  const param = arg.name.text
  const fields = new Set<string>()
  let key = '',
    bad = false
  function inspect(n: ts.Node) {
    if (ts.isIdentifier(n) && n.text === 'localStorage') {
      const p = n.parent
      if (
        key ||
        !ts.isPropertyAccessExpression(p) ||
        p.expression !== n ||
        p.name.text !== 'getItem' ||
        !ts.isCallExpression(p.parent) ||
        p.parent.expression !== p ||
        p.parent.arguments.length !== 1 ||
        !ts.isStringLiteral(p.parent.arguments[0])
      )
        bad = true
      else key = p.parent.arguments[0].text
    }
    if (
      ts.isIdentifier(n) &&
      n.text === param &&
      ts.isPropertyAccessExpression(n.parent) &&
      n.parent.expression === n
    )
      fields.add(n.parent.name.text)
    if (
      ts.isIdentifier(n) &&
      ['document', 'fetch', 'globalThis', 'sessionStorage', 'window', 'process', '__pxSetting'].includes(
        n.text,
      )
    )
      bad = true
    ts.forEachChild(n, inspect)
  }
  inspect(fn.body)
  if (bad || !/^(?:percentage|feeRate|commissionRate|discountRate|taxRate|serviceFee)$/.test(key)) return
  const amount = [...fields].find((k) => ['amount', 'value', 'price', 'subtotal'].includes(k))
  const flag = [...fields].find((k) => ['type', 'isMember', 'includeFee'].includes(k))
  if (
    fields.size !== Number(!!amount) + Number(!!flag) ||
    (!amount && arg.type?.kind !== ts.SyntaxKind.NumberKeyword)
  )
    return
  const signals: string[] = []
  for (const s of file.statements) {
    if (
      !ts.isImportDeclaration(s) ||
      !ts.isStringLiteral(s.moduleSpecifier) ||
      s.moduleSpecifier.text !== 'solid-js'
    )
      continue
    const imports = s.importClause?.namedBindings
    if (imports && ts.isNamedImports(imports))
      for (const e of imports.elements) {
        if (!e.propertyName && ['createSignal', 'createEffect'].includes(e.name.text))
          signals.push(e.name.text)
      }
  }
  let code
  try {
    code = declarationSlice(snapshot.path, file.getFullText(), symbol, signals)
  } catch {
    return
  }
  // The substitute models one synchronous update only. The rule explicitly
  // names this contract and cannot be interpreted as a live framework test.
  const bindings = signals.map((s) =>
    s === 'createSignal' ? 'const createSignal=(x)=>[()=>x,v=>{x=v}];' : 'const createEffect=f=>{f()};',
  )
  const settingName = 'stored' + key[0].toUpperCase() + key.slice(1)
  const controls: Controls = { amount: 'number', [settingName]: 'number' }
  if (flag) controls[flag] = [false, true]
  const inputs = [false, true].map((v, i) => ({
    amount: 100 * (i + 1),
    [settingName]: 2,
    ...(flag ? { [flag]: v } : {}),
  }))
  const read =
    'let __pxSetting;const localStorage={getItem:(name)=>{if(name!==' +
    JSON.stringify(key) +
    ')throw Error("Unsupported setting");return __pxSetting}};'
  const call = amount ? '{' + amount + ':String(q0)' + (flag ? ',' + flag + ':q2' : '') + '}' : 'q0'
  const note =
    'Simulated browser. We supplied ' +
    key +
    ' as stored text' +
    (amount ? ' and the amount as text' : '') +
    (flag ? ', with ' + flag + ' as a boolean' : '') +
    '. ' +
    (signals.length ? 'Signals use a local value and effects run once. ' : '') +
    'No browser or account was accessed.'
  const fixture: Scenario = {
    symbol,
    recipe: 'setting',
    title: note,
    inputs,
    probe:
      'function observe(q0,q1' +
      (flag ? ',q2' : '') +
      '){__pxSetting=String(q1);return ' +
      symbol +
      '(' +
      call +
      ')}',
  }
  const scoped = [read, ...bindings, code].join('\n')
  return {
    controls,
    source: { path: snapshot.path, files: { [snapshot.path]: scoped } },
    fixture,
    percentages: [],
    years: [],
  }
}
