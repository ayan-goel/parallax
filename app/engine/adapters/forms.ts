import { schedule } from './schedule.ts'
import { conventions } from './percent.ts'
import { objectState } from './object-state.ts'
import { setting } from './settings.ts'
import ts from 'typescript'
import type { Snapshot } from './contract.ts'
import type { Scenario } from './scenarios.ts'
import type { Controls } from '../trials.ts'
import type { Atom } from '../types.ts'
import { recordShape } from './imported.ts'
import { literalChoices } from './choices.ts'

export type Recipe = {
  fixture: Scenario
  source: Snapshot
  controls: Controls
  percentages: string[]
  years: string[]
  months?: string[]
}
type Fn = ts.ArrowFunction | ts.FunctionDeclaration | ts.FunctionExpression
function named(
  statements: readonly ts.Statement[],
  name: string,
): { fn: Fn; statement: ts.Statement } | undefined {
  const matches: { fn: Fn; statement: ts.Statement }[] = []
  for (const s of statements) {
    if (ts.isFunctionDeclaration(s) && s.name?.text === name && s.body)
      matches.push({ fn: s, statement: s })
    if (
      ts.isVariableStatement(s) &&
      s.declarationList.declarations.length === 1 &&
      s.declarationList.flags & ts.NodeFlags.Const
    ) {
      const v = s.declarationList.declarations[0]
      if (
        v.name.getText() === name &&
        v.initializer &&
        ts.isCallExpression(v.initializer) &&
        v.initializer.expression.getText() === 'useCallback' &&
        v.initializer.arguments.length === 2 &&
        ts.isArrowFunction(v.initializer.arguments[0]) &&
        ts.isArrayLiteralExpression(v.initializer.arguments[1])
      )
        matches.push({ fn: v.initializer.arguments[0], statement: s })
      if (
        v.name.getText() === name &&
        v.initializer &&
        (ts.isArrowFunction(v.initializer) || ts.isFunctionExpression(v.initializer))
      )
        matches.push({ fn: v.initializer, statement: s })
    }
  }
  const found = matches[0]
  if (
    matches.length === 1 &&
    found.fn.body &&
    !found.fn.asteriskToken &&
    !found.fn.modifiers?.some((m) => m.kind === ts.SyntaxKind.AsyncKeyword)
  )
    return found
}
const safe = (s: string) =>
  /^[A-Za-z][a-zA-Z0-9_]{0,47}$/.test(s) &&
  ![
    'prototype',
    'constructor',
    'observe',
    'arguments',
    'globalThis',
    'String',
    'Number',
    'Math',
  ].includes(s)
const target =
  /^(?:calculate|compute|calc|get)(?:Result|Monthly|Loan|Mortgage|Tax|Income|Payment|Interest|Fee|EMI|Price|Total|Repayment|Installment|Shipping|Discount|Refund|Commission)/i
export function plansFor(snapshot: Snapshot, symbols: string[]) {
  const file = ts.createSourceFile(
    snapshot.path,
    snapshot.files[snapshot.path],
    ts.ScriptTarget.ES2022,
    true,
  )
  const plans = new Map<string, Recipe>()
  for (const symbol of symbols) {
    const parts = symbol.split('.')
    if (parts.length > 2 || !parts.every(safe)) continue
    const stored =
      parts.length === 1 &&
      file.text.includes('localStorage.getItem') &&
      /(?:fee|tax|commission|price|discount|calculat)/i.test(symbol)
    if (!stored && !target.test(parts.at(-1)!)) continue
    const outer = named(file.statements, parts[0])
    if (!outer) continue
    const plan =
      parts.length === 2
        ? form(snapshot, file, outer.fn, symbol)
        : (schedule(snapshot, symbol, outer.fn) ??
          (stored ? setting(snapshot, file, symbol, outer.fn) : undefined) ??
          record(snapshot, file, outer.fn, symbol))
    if (plan) plans.set(symbol, plan)
    if (plans.size >= 6) break
  }
  return plans
}

function record(snapshot: Snapshot, file: ts.SourceFile, fn: Fn, symbol: string): Recipe | undefined {
  const [param] = fn.parameters
  if (
    fn.parameters.length !== 1 ||
    !param.type ||
    param.questionToken ||
    param.initializer ||
    !ts.isObjectBindingPattern(param.name)
  )
    return
  let fields
  try {
    fields = recordShape(snapshot, file)(param.type)
  } catch {
    return
  }
  if (!fields.length || fields.length > 6 || fields.length !== param.name.elements.length) return
  const controls: Controls = {}
  for (const element of param.name.elements) {
    if (
      !ts.isIdentifier(element.name) ||
      element.initializer ||
      element.propertyName ||
      element.dotDotDotToken ||
      !safe(element.name.text)
    )
      return
    const name = element.name.text
    const f = fields.find((p) => p.name.getText() === name)
    if (!f?.type) return
    if (f.type.kind === ts.SyntaxKind.NumberKeyword) controls[name] = 'number'
    else if (f.type.kind === ts.SyntaxKind.BooleanKeyword) controls[name] = [true, false]
    else {
      const list = literalChoices(f.type, snapshot)
      if (!list.length) return
      controls[name] = list
    }
  }
  return make(
    'record',
    snapshot,
    symbol,
    controls,
    fn.body!,
    Object.keys(controls)
      .map((n, i) => n + ':q' + i)
      .join(','),
    'Typed record with generated values. Optional fields omitted.',
  )
}

function form(snapshot: Snapshot, file: ts.SourceFile, outer: Fn, symbol: string): Recipe | undefined {
  if (!outer.body || !ts.isBlock(outer.body)) return
  const imports = file.statements.filter(ts.isImportDeclaration)
  const react = imports.some(
    (s) =>
      ts.isStringLiteral(s.moduleSpecifier) &&
      s.moduleSpecifier.text === 'react' &&
      s.importClause?.namedBindings &&
      ts.isNamedImports(s.importClause.namedBindings) &&
      s.importClause.namedBindings.elements.some(
        (v) => v.name.text === 'useState' && !v.propertyName && !v.isTypeOnly,
      ),
  )
  if (!react) return
  const [owner, name] = symbol.split('.')
  const method = named(outer.body.statements, name)
  if (!method || method.fn.parameters.length || !method.fn.body || method.statement.getWidth() > 6000)
    return
  const memoized = ts.isCallExpression(method.fn.parent)
  if (
    memoized &&
    !imports.some(
      (s) =>
        ts.isStringLiteral(s.moduleSpecifier) &&
        s.moduleSpecifier.text === 'react' &&
        s.importClause?.namedBindings &&
        ts.isNamedImports(s.importClause.namedBindings) &&
        s.importClause.namedBindings.elements.some(
          (v) => v.name.text === 'useCallback' && !v.propertyName && !v.isTypeOnly,
        ),
    )
  )
    return
  const identifiers = new Set<string>()
  let unsupported = false
  function visit(node: ts.Node) {
    if (ts.isIdentifier(node)) {
      identifiers.add(node.text)
      if (
        node.text.startsWith('__px') ||
        [
          'eval',
          'require',
          'globalThis',
          'fetch',
          'window',
          'document',
          'process',
          'console',
          'setTimeout',
          'arguments',
        ].includes(node.text)
      )
        unsupported = true
    }
    if (
      ts.isFunctionLike(node) ||
      ts.isIterationStatement(node, false) ||
      node.kind === ts.SyntaxKind.ThisKeyword ||
      ts.isAwaitExpression(node)
    )
      unsupported = true
    ts.forEachChild(node, visit)
  }
  visit(method.fn.body)
  if (unsupported) return
  const fields: { name: string; fromString: boolean }[] = []
  let object: ReturnType<typeof objectState>
  const writes: { name: string; setter: string }[] = []
  for (const s of outer.body.statements) {
    if (
      !ts.isVariableStatement(s) ||
      s.declarationList.declarations.length !== 1 ||
      !(s.declarationList.flags & ts.NodeFlags.Const)
    )
      continue
    const v = s.declarationList.declarations[0],
      init = v.initializer
    if (
      !init ||
      !ts.isCallExpression(init) ||
      init.expression.getText() !== 'useState' ||
      !ts.isArrayBindingPattern(v.name) ||
      v.name.elements.length !== 2
    )
      continue
    const [read, write] = v.name.elements.map((e) => e.getText())
    if (!safe(read) || !safe(write)) continue
    if (identifiers.has(write)) writes.push({ name: read, setter: write })
    if (!identifiers.has(read)) continue
    const value = init.arguments[0]
    if (value && ts.isObjectLiteralExpression(value)) {
      if (object || fields.length) return
      object = objectState(snapshot, file, init, method.fn.body)
      if (!object || object.stateName !== read) return
      continue
    }
    if (
      object ||
      init.arguments.length !== 1 ||
      (!ts.isStringLiteral(value) && !ts.isNumericLiteral(value))
    )
      return
    fields.push({ name: read, fromString: ts.isStringLiteral(value) })
  }
  if ((!fields.length && !object) || fields.length > 6 || writes.length !== 1) return
  const output = writes[0]
  if (
    !/emi|payment|result|interest|amount|total|tax|cost|fee|price|output|discount|refund/i.test(
      output.name,
    )
  )
    return
  // Use the handler declaration verbatim. The synthetic scope has only
  // scalar state and a single-write receiver. Never mount the component,
  // run effects, supply navigation/PDF APIs or assume a missing result.
  const controls: Controls = object?.shape ?? Object.fromEntries(fields.map((f) => [f.name, 'number']))
  const values =
    object?.init ??
    fields
      .map(
        (f, i) => 'const ' + f.name + '=' + (f.fromString ? 'String(__px' + i + ')' : '__px' + i) + ';',
      )
      .join('\n')
  const body =
    'function ' +
    owner +
    '(' +
    Object.keys(controls)
      .map((_, i) => '__px' + i)
      .join(',') +
    '){\n' +
    values +
    '\nlet __pxValue;let __pxCount=0;const ' +
    output.setter +
    '=(v)=>{__pxCount++;__pxValue=v};\n' +
    (memoized ? 'const ' + name + '=' + method.fn.getText() : method.statement.getText()) +
    ';\n' +
    name +
    '();if(__pxCount!==1)throw new Error("Expected exactly one update");return __pxValue;}'
  const desc =
    'Simulated form. The original handler ran with synthetic ' +
    (object
      ? 'record fields ' + Object.keys(controls).join(', ')
      : fields.map((f) => f.name + (f.fromString ? ' (text)' : ' (number)')).join(', ')) +
    '. Only the value sent to ' +
    output.setter +
    ' was observed. Rendering, other component code and effects were skipped.'
  return make(
    'form',
    { path: snapshot.path, files: { [snapshot.path]: body } },
    symbol,
    controls,
    method.fn.body,
    '',
    desc,
  )
}

function make(
  kind: 'form' | 'record',
  source: Snapshot,
  symbol: string,
  controls: Controls,
  body: ts.Node,
  props: string,
  description: string,
): Recipe | undefined {
  const keys = Object.keys(controls)
  if (!keys.some((k) => controls[k] === 'number')) return
  const names = keys.map((_, i) => 'q' + i).join(',')
  const target = symbol.split('.')[0]
  const call = target + '(' + (kind === 'record' ? '{' + props + '}' : names) + ')'
  const inputs = [1, 2].map((i) => {
    const input: Record<string, Atom> = {}
    for (const key of keys) {
      const axis = controls[key]
      input[key] = Array.isArray(axis)
        ? axis[(i - 1) % axis.length]
        : /months/i.test(key)
          ? 12 * i
          : /rate|years|tenure|duration/i.test(key)
            ? 5 * i
            : /age/i.test(key)
              ? 30
              : 1000 * i
    }
    return input
  })
  const units = conventions(body, keys)
  const fixture: Scenario = {
    symbol,
    recipe: kind,
    title: description,
    inputs,
    probe: 'function observe(' + names + '){return ' + call + '}',
  }
  return { fixture, source, controls, ...units }
}
