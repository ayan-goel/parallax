// Mine call shapes without importing test modules or evaluating a test file.
// Only literal data crosses this boundary. The selected operation still
// has to run on both sides and satisfy ordinary scenario reach checks.
import ts from 'typescript'
import type { Atom } from '../types.ts'
import { constants } from './mining.ts'
import type { Snapshot } from './contract.ts'
import type { Scenario } from './scenarios.ts'

const key = (text: string) =>
  /^[A-Za-z_][A-Za-z0-9_]{0,40}$/.test(text) &&
  !['constructor', 'prototype', '__proto__', 'observe'].includes(text)
function invalid(): never {
  throw Error('Not a literal argument')
}
function binding(id: ts.Identifier): ts.Expression {
  let node: ts.Node = id
  while (node.parent) {
    node = node.parent
    if (
      ts.isFunctionLike(node) &&
      node.parameters.some((p) => !ts.isIdentifier(p.name) || p.name.text === id.text)
    )
      invalid()
    if (!ts.isBlock(node) && !ts.isSourceFile(node)) continue
    for (const statement of node.statements) {
      if (!ts.isVariableStatement(statement)) continue
      for (const d of statement.declarationList.declarations) {
        if (!ts.isIdentifier(d.name) || d.name.text !== id.text) continue
        if (
          !(statement.declarationList.flags & ts.NodeFlags.Const) ||
          !d.initializer ||
          d.end >= id.getStart()
        )
          invalid()
        return d.initializer
      }
    }
  }
  return invalid()
}

function recipe(call: ts.CallExpression, targets: Set<string>) {
  const fn = call.expression
  let symbol = '',
    ctor: ts.NewExpression | undefined
  if (ts.isIdentifier(fn) && key(fn.text)) symbol = fn.text
  else if (ts.isPropertyAccessExpression(fn) && key(fn.name.text)) {
    const root = ts.isIdentifier(fn.expression) ? binding(fn.expression) : fn.expression
    if (!ts.isNewExpression(root) || !ts.isIdentifier(root.expression) || !key(root.expression.text))
      return
    ctor = root
    symbol = root.expression.text + '.' + fn.name.text
  } else return
  if (!targets.has(symbol) || call.questionDotToken) return
  const row: Record<string, Atom> = Object.create(null)
  let nodes = 0,
    structured = false
  function from(expr: ts.Expression, name: string, depth: number): string {
    if (depth > 6 || ++nodes > 48 || !key(name)) return invalid()
    if (ts.isIdentifier(expr)) return from(binding(expr), name, depth + 1)
    if (ts.isAsExpression(expr) || ts.isParenthesizedExpression(expr) || ts.isSatisfiesExpression(expr))
      return from(expr.expression, name, depth + 1)
    if (ts.isObjectLiteralExpression(expr)) {
      structured = true
      if (!expr.properties.length || expr.properties.length > 8) return invalid()
      const seen = new Set<string>()
      const fields = expr.properties.map((p) => {
        if (
          (!ts.isPropertyAssignment(p) && !ts.isShorthandPropertyAssignment(p)) ||
          (!ts.isIdentifier(p.name) && !ts.isStringLiteral(p.name)) ||
          !key(p.name.text) ||
          seen.has(p.name.text)
        )
          return invalid()
        seen.add(p.name.text)
        const value = ts.isShorthandPropertyAssignment(p) ? p.name : p.initializer
        return JSON.stringify(p.name.text) + ':' + from(value, name + '_' + p.name.text, depth + 1)
      })
      return '{' + fields.join(',') + '}'
    }
    const literal = constants(expr)
    const index = Object.keys(row).length
    if (
      literal === undefined ||
      index >= 8 ||
      Object.hasOwn(row, name) ||
      (typeof literal === 'string' && literal.length > 80)
    )
      return invalid()
    row[name] = literal
    return 'p' + index
  }
  function args(expr: ts.CallExpression | ts.NewExpression, prefix: string) {
    if ((expr.arguments?.length ?? 0) > 8) invalid()
    return (expr.arguments ?? []).map((arg, i) => from(arg, prefix + (i + 1), 0)).join(',')
  }
  const [root, method] = symbol.split('.')
  const target = ctor ? 'new ' + root + '(' + args(ctor, 'initial') + ').' + method : root
  const body = target + '(' + args(call, 'arg') + ')'
  if (!structured || !Object.keys(row).length) return
  const names = Object.keys(row)
  const probe = 'function observe(' + names.map((_, i) => 'p' + i).join(',') + '){return ' + body + '}'
  return { symbol, row, probe }
}

export function literalCalls(snapshot: Snapshot, targets: Set<string>) {
  const groups = new Map<string, Scenario>()
  for (const [path, text] of Object.entries(snapshot.files)
    .filter(([p]) => /(?:^|[./])(?:test|spec)\.[cm]?[jt]sx?$/.test(p))
    .slice(0, 4)) {
    const file = ts.createSourceFile(path, text.slice(0, 64000), ts.ScriptTarget.ES2022, true)
    if ((file as unknown as { parseDiagnostics: unknown[] }).parseDiagnostics.length) continue
    let budget = 128
    function visit(node: ts.Node) {
      if (budget <= 0) return
      if (ts.isCallExpression(node)) {
        budget--
        try {
          const shape = recipe(node, targets)
          if (shape) {
            const { symbol, probe, row } = shape
            const group = groups.get(probe) ?? {
              symbol,
              probe,
              literalTest: path,
              title: 'Literal call shape from ' + path + '. Replayed in isolation without test setup',
              inputs: [],
            }
            if (
              group.inputs.length < 32 &&
              !group.inputs.some((example) => JSON.stringify(example) === JSON.stringify(row))
            )
              group.inputs.push(row)
            groups.set(probe, group)
          }
        } catch {
          /* One unresolvable call does not grant permission to evaluate its argument. */
        }
      }
      ts.forEachChild(node, visit)
    }
    visit(file)
  }
  // Use the most frequent portable shape first, stable in source order on ties.
  return [...groups.values()].sort((a, b) => b.inputs.length - a.inputs.length).slice(0, 6)
}
