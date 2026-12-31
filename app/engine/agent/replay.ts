import { requireFields } from './arguments.ts'
import ts from 'typescript'
import { randomInt } from 'node:crypto'
import type { Executable, Snapshot } from '../adapters/contract.ts'
import { compileOperation, replayModule } from '../adapters/module.ts'
import type { Scenario } from '../adapters/scenarios.ts'
import { inventory } from '../adapters/typescript.ts'
import { equal, type Atom } from '../types.ts'
import { record, validatePlan, type Plan, type Data } from './plan.ts'

type Span = [number, number, boolean]
export function scenarioFor(plan: Plan): Scenario {
  return {
    symbol: plan.symbol,
    agent: plan,
    title:
      'Codex example · ' +
      plan.meaning +
      ' · ' +
      (plan.mode === 'slice'
        ? 'Isolated declaration. Caller and initialization excluded.'
        : 'Linked module.') +
      ' ' +
      plan.assumptions.join(' '),
    inputs: [{ example: 1 }],
    probe: '',
  }
}
// Values never become expressions. A form stub has exactly one capability,
// returning an entered value by key. No other executable substitute exists.
function literal(value: Data): string {
  const json = (v: Data) => 'JSON.parse(' + JSON.stringify(JSON.stringify(v)) + ')'
  if (record(value) && record(value.$form)) return '({get:k=>({value:' + json(value.$form) + '[k]})})'
  return json(value)
}
function bind(source: Snapshot, plan: Plan) {
  validatePlan(plan)
  const { path, symbol } = plan
  if (path !== source.path || !Object.hasOwn(source.files, path)) throw Error('Operation moved.')
  const raw = source.files[path],
    all = inventory(path, raw)
  const original = all.get(symbol)
  if (
    !original ||
    original.generator ||
    original.dynamicStep ||
    original.defaultExport ||
    all.has(symbol + ' #2')
  )
    throw Error('No unique eligible operation.')
  const named = symbol.split('.').at(-1)!
  const fn = ts.createSourceFile(path, raw, ts.ScriptTarget.ES2022, true)
  let target: ts.FunctionLikeDeclaration | undefined
  function visit(n: ts.Node) {
    if (ts.isFunctionLike(n) && 'body' in n && n.body?.getStart() === original!.body[0]) target = n
    ts.forEachChild(n, visit)
  }
  visit(fn)
  if (!target?.body || target.body.end !== original.body[1]) throw Error('Invalid source location.')
  requireFields(source, target, plan.args)
  const method = ts.isMethodDeclaration(target) || ts.isGetAccessorDeclaration(target)
  const get = ts.isGetAccessorDeclaration(target)
  if (
    target.parameters.some((p) => p.dotDotDotToken) ||
    plan.args.length > target.parameters.length ||
    target.parameters.slice(plan.args.length).some((p) => !p.initializer && !p.questionToken)
  )
    throw Error('The supplied arguments do not match the declaration.')
  if ((!method && Object.keys(plan.receiver).length) || (get && plan.args.length))
    throw Error('Wrong receiver.')
  let snapshot = source
  let span: Span = original.body
  const args = plan.args.map(literal).join(',')
  let call = named + '(' + args + ')'
  let start = ''
  if (plan.mode === 'module') {
    if (!original.standalone || method) throw Error('Module mode needs a named top-level function.')
  } else {
    const defs: string[] = [],
      members: string[] = []
    for (const key of plan.helpers) {
      if (key === named || key === plan.capture) throw Error('The helper conflicts with the target.')
      const matches = fn.statements.filter(
        (n) =>
          ((ts.isFunctionDeclaration(n) || ts.isEnumDeclaration(n) || ts.isClassDeclaration(n)) &&
            n.name?.text === key) ||
          (ts.isVariableStatement(n) &&
            n.declarationList.declarations.length === 1 &&
            n.declarationList.declarations[0].name.getText() === key),
      )
      const local = method ? all.get(symbol.split('.')[0] + '.' + key) : undefined
      if (matches.length + (local ? 1 : 0) !== 1) throw Error('Missing or ambiguous helper ' + key)
      if (local) members.push(local.source)
      else defs.push(matches[0].getText())
    }
    for (const [key, v] of Object.entries(plan.state)) defs.push('const ' + key + '=' + literal(v) + ';')
    if (plan.capture) {
      if (!new RegExp('\\b' + plan.capture + '\\s*\\(').test(original.source))
        throw Error('No direct setter call.')
      defs.push('let __paLast,__paWrites=0;const ' + plan.capture + '=v=>{__paLast=v;__paWrites++};')
    }
    let prefix = defs.join('\n') + '\n',
      suffix = ''
    if (method) {
      if (
        !ts.isClassDeclaration(target.parent) ||
        target.modifiers?.some((m) => m.kind === ts.SyntaxKind.StaticKeyword)
      )
        throw Error('Only an instance method is supported.')
      if (
        Object.hasOwn(plan.receiver, named) ||
        plan.helpers.some((k) => Object.hasOwn(plan.receiver, k))
      )
        throw Error('Receiver shadows an operation.')
      prefix += 'class __paClass{\n' + members.join('\n') + '\n'
      suffix = '\n}'
      start =
        'const __paInstance=Object.assign(Object.create(__paClass.prototype),{' +
        Object.entries(plan.receiver)
          .map(([k, v]) => JSON.stringify(k) + ':' + literal(v))
          .join(',') +
        '});'
      call = '__paInstance.' + named + (get ? '' : '(' + args + ')')
    } else if (ts.isArrowFunction(target) || ts.isFunctionExpression(target)) {
      prefix += 'const ' + named + '=('
      suffix = ');'
    } else if (!ts.isFunctionDeclaration(target) || target.name?.text !== named)
      throw Error('Unsupported closure.')
    const rawFn = raw.slice(target.getStart(), target.end)
    const code = prefix + rawFn + suffix
    const shift = prefix.length - target.getStart()
    span = [original.body[0] + shift, original.body[1] + shift, original.body[2]]
    if (code.slice(span[0], span[1]) !== target.body.getText()) throw Error('Target bytes differ.')
    snapshot = { path, files: { [path]: code } }
  }
  const select = plan.field.map((k) => '[' + JSON.stringify(k) + ']').join('')
  const probe =
    'async function __paObserve(example){' +
    start +
    'const __paReturned=await ' +
    call +
    ';' +
    (plan.capture
      ? 'if(__paWrites!==1)throw new Error("Expected one state update");return __paLast'
      : 'return __paReturned') +
    select +
    ';}'
  return { snapshot, span, probe, line: original.line, original: original.source }
}
// Recover the selected value only through the current body. The two
// interventions run on disposable copies; neither can create evidence.
export async function verifyPlan(source: Snapshot, plan: Plan) {
  const { snapshot, span, probe, line, original } = bind(source, plan)
  const fixture = scenarioFor(plan)
  async function run(code: string, trace = false) {
    const program = await compileOperation(
      { ...snapshot, files: { ...snapshot.files, [snapshot.path]: code } },
      '__paObserve',
      ['example'],
      { ...fixture, probe },
      trace ? span : undefined,
    )
    if (!program.dependencies.includes(snapshot.path)) throw Error('The selected source did not link.')
    const hits: boolean[] = []
    const [value] = replayModule(program, [[1]], hits)
    if (trace && !hits[0]) throw Error('No entry into the original operation.')
    return { program, value }
  }
  const raw = snapshot.files[snapshot.path]
  const { program, value } = await run(raw)
  if (typeof value === 'object' && 'threw' in value) throw Error('No portable result for this case.')
  const traced = await run(raw, true)
  if (!equal(value, traced.value)) throw Error('Tracing changed the observation.')
  const replace = (expr: string) =>
    raw.slice(0, span[0]) + (span[2] ? '{return ' + expr + '}' : '(' + expr + ')') + raw.slice(span[1])
  const disabled = await run(replace('(()=>{throw new Error("No target")})()'))
  if (equal(disabled.value, value)) throw Error('Output survived removing the target.')
  const marker = -randomInt(100000000, 999999999)
  let changed: unknown = marker
  for (const k of [...plan.field].reverse()) changed = { [k]: changed }
  const patch = JSON.stringify(changed)
  const marked = await run(replace(plan.capture ? plan.capture + '(' + patch + ')' : patch))
  if (marked.value !== marker) throw Error('The selected result did not follow the target output.')
  program.fixture = fixture
  return { value, checks: ['entered', 'repeat', 'knockout', 'dataflow'], program, line, original }
}
