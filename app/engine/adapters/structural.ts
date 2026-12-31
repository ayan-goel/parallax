// Infer a small input model from how an operation consumes an interface.
// Synthesized collaborators are evidence assumptions, never production calls.
import ts from 'typescript'
import type { Scenario } from './scenarios.ts'
import type { Job } from './contract.ts'

const safe = (name: string) =>
  /^[A-Za-z_$][A-Za-z0-9_$]*$/.test(name) && !['constructor', '__proto__', 'prototype'].includes(name)
function pathFor(source: string, path: string) {
  const file = ts.createSourceFile(path, source, ts.ScriptTarget.ES2022, true)
  const plans = new Map<
    string,
    { root: string; method: string; action: string; get: string; list: string; predicate: string }
  >()
  function visit(n: ts.Node) {
    if (
      ts.isCallExpression(n) &&
      ts.isPropertyAccessExpression(n.expression) &&
      ['some', 'every'].includes(n.expression.name.text)
    ) {
      const list = n.expression.expression,
        cb = n.arguments[0]
      if (
        !ts.isPropertyAccessExpression(list) ||
        !ts.isCallExpression(list.expression) ||
        !ts.isPropertyAccessExpression(list.expression.expression) ||
        list.expression.arguments.length
      )
        return
      const get = list.expression.expression
      if (
        !cb ||
        !ts.isArrowFunction(cb) ||
        !ts.isCallExpression(cb.body) ||
        cb.body.arguments.length ||
        !ts.isPropertyAccessExpression(cb.body.expression) ||
        cb.parameters[0]?.name.getText() !== cb.body.expression.expression.getText()
      )
        return
      const layers: string[] = []
      let parent: ts.Node = n
      while (!ts.isSourceFile(parent)) {
        if (ts.isPropertyAssignment(parent) && ts.isArrowFunction(parent.initializer))
          layers.push(parent.name.getText())
        if (
          ts.isVariableDeclaration(parent) &&
          parent.initializer &&
          ts.isObjectLiteralExpression(parent.initializer)
        )
          break
        parent = parent.parent
      }
      if (layers.length !== 2 || !ts.isVariableDeclaration(parent)) return
      const [action, method] = layers
      const plan = {
        root: parent.name.getText(),
        method,
        action,
        get: get.name.text,
        list: list.name.text,
        predicate: cb.body.expression.name.text,
      }
      if (Object.values(plan).every(safe)) plans.set(method + '.' + action, plan)
    }
    ts.forEachChild(n, visit)
  }
  visit(file)
  return plans
}

export function structural(job: Job): Scenario[] {
  const a = pathFor(job.base.files[job.base.path] ?? '', job.base.path)
  const b = pathFor(job.head.files[job.head.path] ?? '', job.head.path)
  const result: Scenario[] = []
  for (const [symbol, left] of a) {
    const right = b.get(symbol)
    if (
      !right ||
      left.get === right.get ||
      left.method !== right.method ||
      left.root !== right.root ||
      left.list !== right.list ||
      left.predicate !== right.predicate
    )
      continue
    const inputs = []
    for (const x of [false, true])
      for (const y of [false, true]) inputs.push({ [left.get]: x, [right.get]: y })
    const probe = `function observe(a,b){
 const row=value=>({${left.predicate}:()=>value})
 const source={${left.get}:()=>({${left.list}:[row(a)]}),${right.get}:()=>({${right.list}:[row(b)]})}
 return ${left.root}.${left.method}(source).${left.action}()
 }`
    for (const name of [left.method, symbol])
      result.push({
        symbol: name,
        inputs,
        probe,
        title:
          'Generated doubles · one item per source, flags vary independently. Real datasets may constrain these combinations.',
      })
  }
  return result
}

// A common selection API takes a list, a predicate and a context and
// returns a record of collections. Derive a probe from the actual returned
// fields. Observe only collection size, never claim full result equality.
export function collectionFixtures(job: Job): Scenario[] {
  const path = job.head.path
  if (!job.head.files[path]) return []
  const file = ts.createSourceFile(path, job.head.files[path], ts.ScriptTarget.ES2022, true)
  const proposals: Scenario[] = []
  for (const node of file.statements) {
    if (
      !ts.isFunctionDeclaration(node) ||
      !node.name ||
      !node.body ||
      !safe(node.name.text) ||
      node.parameters.length !== 3
    )
      continue
    const [list, selector, context] = node.parameters
    if (
      !list.type ||
      !ts.isArrayTypeNode(list.type) ||
      !selector.type ||
      !ts.isFunctionTypeNode(selector.type) ||
      !safe(context.name.getText())
    )
      continue
    const body = node.body.getText()
    const returned = node.body.statements.find(ts.isReturnStatement)?.expression
    if (!returned || !ts.isObjectLiteralExpression(returned)) continue
    const arrays = node.body.statements
      .filter(ts.isVariableStatement)
      .flatMap((s) => [...s.declarationList.declarations])
      .filter((d) => d.initializer && ts.isArrayLiteralExpression(d.initializer))
      .map((d) => d.name.getText())
    const prop = returned.properties.find(
      (p) => ts.isPropertyAssignment(p) && arrays.includes(p.initializer.getText()),
    )
    const key = prop?.name?.getText()
    if (!key || !safe(key)) continue
    const ctxt: Record<string, unknown> = Object.create(null)
    const fields: Record<string, unknown> = Object.create(null)
    function find(root: ts.Node, receiver: string, map: Record<string, unknown>) {
      if (
        ts.isPropertyAccessExpression(root) &&
        root.expression.getText() === receiver &&
        safe(root.name.text)
      ) {
        const member = root.name.text
        if (ts.isPropertyAccessExpression(root.parent) && root.parent.name.text === 'length')
          map[member] = []
        else if (!(member in map)) map[member] = {}
      }
      ts.forEachChild(root, (n) => find(n, receiver, map))
    }
    for (const [p, text] of Object.entries(job.head.files)) {
      if (text.includes(context.name.getText() + '.') && text.length < 60000)
        find(ts.createSourceFile(p, text, ts.ScriptTarget.ES2022, true), context.name.getText(), ctxt)
    }
    const rowVar = body.match(/(?:let|const)\s+(\w+)\s*=\s*\w+\[\w+\]/)?.[1]
    if (rowVar) find(node.body, rowVar, fields)
    // Permit simple, non-recursive input records only. No callable proxies
    // masquerade as application services. Failed fixtures remain unchecked.
    const inputs = [{ include: false }, { include: true }]
    const probe = `function observe(include){ const item=${JSON.stringify(fields)}; const c=${JSON.stringify(ctxt)}; const result=${node.name.text}([item],()=>include,c); return result.${key}.length }`
    const title =
      'Generated one-item fixture · predicate is constant, context is synthetic. Observing ' +
      key +
      '.length only'
    proposals.push({ symbol: node.name.text, title, inputs, probe })
  }
  return proposals
}
