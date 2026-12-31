// A case is an observation at an assertion boundary. Test setup is copied
// only into a guest probe. No assertion library or project code runs on Node.
import ts from 'typescript'
import { posix } from 'node:path'
import type { Snapshot } from './contract.ts'
import type { Scenario } from './scenarios.ts'
import { candidates } from './module.ts'

type Plan = {
  imports: string
  symbol: string
  path: string
  line: number
  setup: string
  actual: string
  input: string
}
function valueOf(call: ts.CallExpression, context?: string) {
  const fn = call.expression
  if (!ts.isPropertyAccessExpression(fn) || call.questionDotToken || !call.arguments.length) return
  const root = fn.expression
  if (
    context &&
    ts.isIdentifier(root) &&
    root.text === context &&
    ['is', 'deepEqual'].includes(fn.name.text) &&
    call.arguments.length >= 2
  )
    return call.arguments[0]
  if (
    ts.isIdentifier(root) &&
    root.text === 'assert' &&
    ['equal', 'strictEqual', 'deepEqual', 'deepStrictEqual'].includes(fn.name.text) &&
    call.arguments.length >= 2
  )
    return call.arguments[0]
  if (
    ts.isCallExpression(root) &&
    ts.isIdentifier(root.expression) &&
    root.expression.text === 'expect' &&
    root.arguments.length === 1 &&
    ['toBe', 'toEqual', 'toStrictEqual', 'toBeCloseTo', 'toMatchObject'].includes(fn.name.text)
  )
    return root.arguments[0]
}
function portable(n: ts.Node): boolean {
  if (
    ts.isIdentifier(n) &&
    (/^(process|require|fetch|eval|Function|globalThis|window|document|global|WebSocket|__answer|__failed|observe|expect|assert|mock|vi|jest|console)$/.test(
      n.text,
    ) ||
      n.text.startsWith('__px_'))
  )
    return false
  if (
    n.kind === ts.SyntaxKind.ImportKeyword ||
    ts.isAwaitExpression(n) ||
    ts.isYieldExpression(n) ||
    ts.isMetaProperty(n)
  )
    return false
  return !ts.forEachChild(n, (c) => !portable(c))
}
function selected(expr: ts.Expression, prior: ts.Statement[], targets: Set<string>) {
  const names = new Map<string, ts.Expression>()
  for (const s of prior)
    if (ts.isVariableStatement(s))
      for (const v of s.declarationList.declarations)
        if (v.initializer && ts.isIdentifier(v.name)) names.set(v.name.text, v.initializer)
  // Trace only the result chain, not every call in setup. A constructor
  // reached while preparing a balance check is not another tested outcome.
  const choices: string[] = []
  function visit(n: ts.Expression, depth = 0) {
    if (depth > 10) return
    if (ts.isIdentifier(n) && names.has(n.text)) return visit(names.get(n.text)!, depth + 1)
    if (ts.isAsExpression(n) || ts.isParenthesizedExpression(n) || ts.isNonNullExpression(n))
      return visit(n.expression, depth + 1)
    // Tests often call a local wrapper that fills in defaults before
    // invoking an imported function. Require trace entry as for direct calls.
    if (ts.isArrowFunction(n) && !ts.isBlock(n.body)) return visit(n.body, depth + 1)
    if (ts.isCallExpression(n) || ts.isNewExpression(n)) {
      visit(n.expression, depth + 1)
      for (const arg of n.arguments ?? [])
        if (ts.isIdentifier(arg) && targets.has(arg.text)) choices.push(arg.text)
      return
    }
    if (ts.isIdentifier(n)) {
      if (targets.has(n.text)) choices.push(n.text)
      return
    }
    if (ts.isPropertyAccessExpression(n)) {
      const hits = [...targets].filter((s) => s.endsWith('.' + n.name.text))
      if (hits.length === 1) choices.push(hits[0])
      visit(n.expression, depth + 1)
    }
  }
  visit(expr)
  return (
    choices.find((s) => !/(?:^|\.)(?:toString|toJSON|valueOf|toNumber|get[A-Z]\w*)$/.test(s)) ??
    choices[0]
  )
}

type Loop = { name: string; rows: ts.ArrayLiteralExpression }
// Preserve the association between cells of a table-driven example. Only
// literal indices used by setup and the observed expression enter the guest.
function expanded(loop: Loop | undefined, prior: ts.Statement[], actual: ts.Expression) {
  if (!loop) return [{ statement: '', values: '' }]
  const indices = new Set<number>()
  let invalid = false
  function visit(n: ts.Node) {
    if (ts.isIdentifier(n) && n.text === loop!.name) {
      const e = n.parent
      if (
        !ts.isElementAccessExpression(e) ||
        e.expression !== n ||
        !ts.isNumericLiteral(e.argumentExpression)
      )
        invalid = true
      else indices.add(Number(e.argumentExpression.text))
    }
    ts.forEachChild(n, visit)
  }
  prior.forEach(visit)
  visit(actual)
  if (invalid || !indices.size || Math.max(...indices) >= 12) return []
  const rows: { statement: string; values: string }[] = []
  for (const row of loop.rows.elements.slice(0, 10)) {
    if (
      !ts.isArrayLiteralExpression(row) ||
      row.elements.length > 12 ||
      row.elements.some(ts.isSpreadElement)
    )
      continue
    const used = [...indices].every(
      (i) =>
        row.elements[i] &&
        portable(row.elements[i]) &&
        row.elements[i].getWidth() < 160 &&
        !ts.isOmittedExpression(row.elements[i]),
    )
    if (!used) continue
    const cells = row.elements.map((v, i) => (indices.has(i) ? v.getText() : 'null'))
    rows.push({
      statement: 'const ' + loop.name + '=[' + cells.join(',') + '];',
      values: [...indices]
        .sort((a, b) => a - b)
        .map((i) => cells[i])
        .join(', '),
    })
  }
  return rows
}

function cases(path: string, text: string, snapshot: Snapshot, targets: Set<string>) {
  const file = ts.createSourceFile(path, text, ts.ScriptTarget.ES2022, true)
  if ((file as unknown as { parseDiagnostics: unknown[] }).parseDiagnostics.length) return []
  const imports: string[] = []
  for (const s of file.statements) {
    if (
      !ts.isImportDeclaration(s) ||
      !ts.isStringLiteral(s.moduleSpecifier) ||
      !s.importClause ||
      s.importClause.isTypeOnly
    )
      continue
    const spec = s.moduleSpecifier.text
    let target = candidates(spec, path).find((p) => Object.hasOwn(snapshot.files, p))
    if (!target && snapshot.localPackages?.includes(spec.split('/')[0])) {
      const sub = spec.split('/').slice(1).join('/') || 'index'
      const possible = ['src/' + sub + '.ts', 'src/' + sub + '/index.ts'].filter((p) =>
        Object.hasOwn(snapshot.files, p),
      )
      if (possible.length === 1) target = possible[0]
    }
    if (!target || target === path || /(?:^|[./])(?:test|spec)\./.test(target)) continue
    const local = posix.relative(posix.dirname(snapshot.path), target)
    imports.push('import ' + s.importClause.getText() + ' from ' + JSON.stringify('./' + local) + ';')
  }
  if (!imports.length) return []
  const ava = file.statements.some(
    (s) =>
      ts.isImportDeclaration(s) &&
      ts.isStringLiteral(s.moduleSpecifier) &&
      s.moduleSpecifier.text === 'ava' &&
      s.importClause?.name?.text === 'test',
  )
  const plans: Plan[] = []
  function suite(
    statements: ts.NodeArray<ts.Statement>,
    outer: ts.Statement[],
    depth: number,
    loop?: Loop,
  ) {
    if (depth > 4 || plans.length >= 48) return
    const context = [...outer]
    // A missing setup hook could make an example mean something different.
    // Only straight-line setup declared in this suite is eligible.
    if (
      statements.some(
        (s) =>
          ts.isExpressionStatement(s) &&
          ts.isCallExpression(s.expression) &&
          /^(beforeAll|setup|before)$/.test(s.expression.expression.getText()),
      )
    )
      return
    for (const s of statements) {
      if (plans.length >= 48) return
      if (
        !loop &&
        ts.isForOfStatement(s) &&
        ts.isBlock(s.statement) &&
        ts.isVariableDeclarationList(s.initializer) &&
        s.initializer.declarations.length === 1 &&
        ts.isIdentifier(s.expression)
      ) {
        const name = s.initializer.declarations[0].name
        const variable = s.expression.text
        const decl = statements.find(
          (x) =>
            ts.isVariableStatement(x) &&
            x.declarationList.declarations.length === 1 &&
            x.declarationList.declarations[0].name.getText() === variable,
        )
        if (
          !decl ||
          !ts.isVariableStatement(decl) ||
          !(decl.declarationList.flags & ts.NodeFlags.Const) ||
          decl.end > s.getStart() ||
          !ts.isIdentifier(name)
        )
          continue
        const rows = decl.declarationList.declarations[0].initializer
        if (rows && ts.isArrayLiteralExpression(rows))
          suite(
            s.statement.statements,
            context.filter((v) => v !== decl),
            depth + 1,
            { name: name.text, rows },
          )
        continue
      }
      if (
        ts.isVariableStatement(s) &&
        s.declarationList.flags & (ts.NodeFlags.Const | ts.NodeFlags.Let) &&
        portable(s) &&
        s.getWidth() < 1200
      )
        context.push(s)
      if (!ts.isExpressionStatement(s) || !ts.isCallExpression(s.expression)) continue
      const call = s.expression,
        name = call.expression.getText()
      if (name === 'beforeEach') {
        const reset = call.arguments[0]
        if (
          !reset ||
          !(ts.isArrowFunction(reset) || ts.isFunctionExpression(reset)) ||
          !ts.isBlock(reset.body) ||
          reset.parameters.length ||
          reset.modifiers?.length ||
          !portable(reset.body) ||
          reset.body.getWidth() > 1200 ||
          reset.body.statements.some((x) => !(ts.isVariableStatement(x) || ts.isExpressionStatement(x)))
        )
          return
        context.push(reset.body)
        continue
      }
      const cb = call.arguments[1]
      if (
        !cb ||
        !(ts.isArrowFunction(cb) || ts.isFunctionExpression(cb)) ||
        (cb.parameters.length &&
          !(
            ava &&
            name === 'test' &&
            cb.parameters.length === 1 &&
            ts.isIdentifier(cb.parameters[0].name)
          )) ||
        !ts.isBlock(cb.body) ||
        cb.modifiers?.length
      )
        continue
      if (name === 'describe') {
        suite(cb.body.statements, context, depth + 1, loop)
        continue
      }
      if (!['it', 'test', 'specify'].includes(name)) continue
      const prior: ts.Statement[] = []
      for (const step of cb.body.statements.slice(0, 12)) {
        const e =
          ts.isExpressionStatement(step) || ts.isReturnStatement(step) ? step.expression : undefined
        const actual =
          e && ts.isCallExpression(e) ? valueOf(e, cb.parameters[0]?.name.getText()) : undefined
        if (actual) {
          if (!portable(actual) || actual.getWidth() > 1000) break
          const symbol = selected(actual, [...context, ...prior], targets)
          if (symbol)
            for (const row of expanded(loop, prior, actual)) {
              const prelude = [
                ...context.map((x) => x.getText() + ';'),
                '{',
                row.statement,
                ...prior.map((x) => x.getText() + ';'),
              ].join('\n')
              if (prelude.length <= 2800)
                plans.push({
                  symbol,
                  imports: imports.join('\n'),
                  path,
                  line: file.getLineAndCharacterOfPosition(step.getStart()).line + 1,
                  setup: prelude,
                  actual: actual.getText(),
                  input:
                    row.values ||
                    prior
                      .map((x) => x.getText())
                      .join(' ')
                      .slice(0, 180) ||
                    actual.getText().slice(0, 180),
                })
            }
          // A prior matcher may mutate its input. Never skip over one to
          // reach a later assertion with an invented initial state.
          break
        }
        if (
          !(ts.isVariableStatement(step) || ts.isExpressionStatement(step)) ||
          step.getWidth() > 1600 ||
          !portable(step)
        )
          break
        prior.push(step)
      }
    }
  }
  suite(file.statements, [], 0)
  return plans
}

export function testCases(snapshot: Snapshot, targets: Set<string>) {
  const data = new Map<string, Plan[]>()
  for (const [path, text] of Object.entries(snapshot.files)
    .filter(
      ([p]) =>
        p !== snapshot.path &&
        (/(?:^|[./])(?:test|spec)\.[cm]?[jt]sx?$/.test(p) || /(^|\/)(?:test|tests|__tests__)\//.test(p)),
    )
    .slice(0, 12)) {
    if (text.length > 64000 || posix.normalize(path) !== path) continue
    for (const p of cases(path, text, snapshot, targets)) {
      const id = p.symbol + '@' + p.path
      const rows = data.get(id) ?? []
      if (rows.length < 5) rows.push(p)
      data.set(id, rows)
    }
  }
  const probes: Scenario[] = []
  for (const group of data.values()) {
    const { symbol, imports } = group[0]
    const rows = group.map((p, i) => ({
      step: i + 1,
      path: p.path,
      line: p.line,
      expression: p.actual,
      input: p.input,
    }))
    const probe =
      imports +
      '\nfunction observe(__case){switch(__case){\n' +
      group
        .map((p, i) => 'case ' + (i + 1) + ':{\n' + p.setup + '\nreturn (' + p.actual + ');\n}}')
        .join('\n') +
      '\n}throw Error("Unknown case")}'
    if (probe.length > 18000) continue
    probes.push({
      symbol,
      title:
        'Replayed test setup and recorded the actual expression. Assertion and later steps excluded',
      probe,
      steps: rows,
      inputs: rows.map(({ step }) => ({ step })),
    })
  }
  return probes.slice(0, 10)
}
