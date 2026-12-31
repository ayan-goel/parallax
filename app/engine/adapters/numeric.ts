import ts from 'typescript'
import { parse, evaluate } from '../runtime.ts'
import { plan, summarize } from '../analyze.ts'
import { equal, type Atom, type Domain } from '../types.ts'
import { replayModule } from './module.ts'
import type { Executable } from './contract.ts'

// Only the isolated declaration is modeled. Accept exact, immutable bindings
// to native min/max and type-only optional markers on supplied arguments.
// Other module initialization and omitted arguments have no proof claim.
export function numericSource(module: string, source: string): string | undefined {
  if (!/\bMath\.(?:min|max)\b/.test(module) || source.length > 16000) return
  const file = ts.createSourceFile('model.ts', source, ts.ScriptTarget.ES2022, true)
  if (file.statements.length !== 1) return
  const root = file.statements[0]
  const d = ts.isVariableStatement(root) ? root.declarationList.declarations[0] : undefined
  const fn = ts.isFunctionDeclaration(root)
    ? root
    : d?.initializer && ts.isArrowFunction(d.initializer)
      ? d.initializer
      : undefined
  if (
    !fn?.body ||
    fn.parameters.some(
      (p) =>
        !ts.isIdentifier(p.name) ||
        p.initializer ||
        !p.type ||
        !['number', 'boolean'].includes(p.type.getText()),
    )
  )
    return
  const names = new Set(fn.parameters.map((p) => p.name.getText()))
  if (names.has('Math')) return
  const aliases = new Map<string, string>()
  const whole = ts.createSourceFile('module.ts', module, ts.ScriptTarget.ES2022, true)
  let valid = true
  function check(n: ts.Node) {
    if (
      ts.isIdentifier(n) &&
      n.text === 'Math' &&
      !(ts.isPropertyAccessExpression(n.parent) && n.parent.expression === n)
    )
      valid = false
    if (
      ts.isBinaryExpression(n) &&
      ts.isPropertyAccessExpression(n.left) &&
      n.left.expression.getText() === 'Math' &&
      n.operatorToken.kind >= ts.SyntaxKind.FirstAssignment &&
      n.operatorToken.kind <= ts.SyntaxKind.LastAssignment
    )
      valid = false
    ts.forEachChild(n, check)
  }
  check(whole)
  if (!valid) return
  for (const statement of whole.statements) {
    if (!ts.isVariableStatement(statement) || !(statement.declarationList.flags & ts.NodeFlags.Const))
      continue
    for (const binding of statement.declarationList.declarations) {
      const value = binding.initializer?.getText()
      if (
        ts.isIdentifier(binding.name) &&
        value &&
        /^Math\.(min|max)$/.test(value) &&
        !names.has(binding.name.text)
      ) {
        if (aliases.has(binding.name.text)) return
        aliases.set(binding.name.text, value)
      }
    }
  }
  const edits: [number, number, string][] = []
  for (const p of fn.parameters)
    if (p.questionToken) edits.push([p.questionToken.getStart(), p.questionToken.end, ''])
  function visit(n: ts.Node) {
    if (ts.isCallExpression(n) && ts.isIdentifier(n.expression) && aliases.has(n.expression.text)) {
      edits.push([n.expression.getStart(), n.expression.end, aliases.get(n.expression.text)!])
    }
    if (
      ts.isBinaryExpression(n) &&
      ts.isIdentifier(n.left) &&
      names.has(n.left.text) &&
      n.right.kind === ts.SyntaxKind.NullKeyword &&
      ['==', '===', '!=', '!=='].includes(n.operatorToken.getText())
    ) {
      // All arguments are explicit Boolean or bounded number values.
      edits.push([n.getStart(), n.end, n.operatorToken.getText().startsWith('!') ? 'true' : 'false'])
    }
    if (ts.isVariableDeclaration(n) || ts.isFunctionLike(n)) valid = false
    ts.forEachChild(n, visit)
  }
  visit(fn.body)
  if (!valid) return
  let text = source
  for (const [start, end, replacement] of edits.sort((a, b) => b[0] - a[0]))
    text = text.slice(0, start) + replacement + text.slice(end)
  if (!/\bMath\.(?:min|max)\b/.test(text)) return
  try {
    parse(text)
    return text
  } catch {
    return
  }
}

export function observations(source: string, domains?: Record<string, Domain>, runner?: Executable) {
  const p = parse(source)
  const names = p.params.map((x) => x.name)
  if (
    runner &&
    (runner.fixture ||
      runner.symbol !== p.name ||
      JSON.stringify(runner.parameters) !== JSON.stringify(names))
  )
    throw Error('Different entry point')
  const axes = plan(p, { domains }, p.thresholds)
  // Cross-check the model input program against the real, unmodified callable.
  // Sampling never discharges the theorem. Any disagreement cancels it.
  const points =
    runner && axes.points.length > 256
      ? Array.from(
          { length: 256 },
          (_, i) => axes.points[Math.floor((i * (axes.points.length - 1)) / 255)],
        )
      : axes.points
  const values = evaluate(p, points)
  if (runner) {
    const original = replayModule(runner, points)
    if (original.some((x, i) => !equal(x, values[i])))
      throw Error('Original callable disagrees with projection')
  }
  const rows = points.map((a, i) => ({
    input: Object.fromEntries(names.map((k, j) => [k, a[j]])) as Record<string, Atom>,
    value: values[i],
  }))
  return {
    names,
    rows,
    result: summarize(p.name, axes.domains, points, values, values, axes.total, 'plain'),
  }
}
