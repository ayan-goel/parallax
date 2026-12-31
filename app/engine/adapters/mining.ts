// Read literal call arguments as seeds. A test file never becomes a module
// and no assertion, framework setup or callback from the file is executed.
import ts from 'typescript'
import type { Atom } from '../types.ts'
import type { Scenario } from './scenarios.ts'
import type { Snapshot } from './contract.ts'

// A signed zero or nonfinite seed would arrive as another value over JSON.
// Use the parser's normalized digits, including separators in array literals.
function numeric(n: number) {
  return Number.isFinite(n) && !Object.is(n, -0) ? n : undefined
}
export function constants(expr: ts.Expression): Atom | undefined {
  if (ts.isNumericLiteral(expr)) return numeric(Number(expr.text))
  if (
    ts.isPrefixUnaryExpression(expr) &&
    expr.operator === ts.SyntaxKind.MinusToken &&
    ts.isNumericLiteral(expr.operand)
  )
    return numeric(-Number(expr.operand.text))
  if (ts.isStringLiteral(expr)) return expr.text
  if (expr.kind === ts.SyntaxKind.TrueKeyword || expr.kind === ts.SyntaxKind.FalseKeyword)
    return expr.kind === ts.SyntaxKind.TrueKeyword
  if (
    ts.isArrayLiteralExpression(expr) &&
    expr.elements.length <= 32 &&
    expr.elements.every(ts.isNumericLiteral)
  ) {
    const numbers = expr.elements.map((v) => (ts.isNumericLiteral(v) ? Number(v.text) : NaN))
    if (numbers.every(Number.isFinite)) return numbers
  }
}
export function testSeeds(files: Record<string, string>, symbol: string) {
  const examples: Atom[][] = []
  for (const [path, source] of Object.entries(files)
    .filter(([p]) => /(?:^|[./])(?:spec|test)\.[cm]?[jt]sx?$/.test(p))
    .slice(0, 6)) {
    const file = ts.createSourceFile(path, source, ts.ScriptTarget.ES2022, true)
    function visit(node: ts.Node) {
      if (examples.length >= 32) return
      if (ts.isCallExpression(node)) {
        const fn = node.expression
        const name = ts.isIdentifier(fn)
          ? fn.text
          : ts.isPropertyAccessExpression(fn)
            ? fn.name.text
            : ''
        if (name === symbol) {
          const args: Atom[] = []
          for (const arg of node.arguments) {
            const value = constants(arg)
            if (value === undefined) break
            args.push(value)
          }
          if (args.length) examples.push(args)
        }
      }
      ts.forEachChild(node, visit)
    }
    visit(file)
  }
  return examples
}

// When a monorepo imports its own barrel, select only uniquely named,
// exported declarations. Always disclose this as a test-only binding.
export function selfBindings(snapshot: Snapshot) {
  const aliases: Record<string, string> = {}
  const files = snapshot.files
  const names = new Map<string, string[]>()
  for (const file of Object.keys(files)) {
    const stem = file
      .split('/')
      .at(-1)!
      .replace(/\.tsx?$/, '')
    if (/^[a-zA-Z_]\w*$/.test(stem) && !file.includes('node_modules/') && file !== snapshot.path) {
      names.set(stem, [...(names.get(stem) ?? []), file])
    }
  }
  const bindings = new Map<string, Set<string>>()
  for (const path of [snapshot.path, ...[...names.values()].flat()]) {
    for (const match of (files[path] ?? '').matchAll(
      /import\s*\{([^}]+)\}\s*from\s*['"]([@\w/-]+)['"]/g,
    )) {
      const dep = match[2]
      if (!/^[@\w-]+(?:\/[\w-]+)?$/.test(dep) || files['node_modules/' + dep + '/__entry']) continue
      for (const n of match[1].split(',').map((v) => v.trim())) {
        const hits = names.get(n)
        if (hits?.length === 1 && /^[a-zA-Z_]\w*$/.test(n)) {
          const set = bindings.get(dep) ?? new Set()
          set.add('export { ' + n + ' } from ' + JSON.stringify('./' + hits[0]))
          bindings.set(dep, set)
        }
      }
    }
  }
  for (const [dep, decl] of bindings) {
    if (!snapshot.localPackages?.includes(dep)) continue
    const key = '__parallax_index_' + Object.keys(aliases).length + '.ts'
    if (Object.hasOwn(files, key)) continue
    files[key] = [...decl].join('\n')
    aliases[dep] = key
  }
  return aliases
}

export function inferredScenario(
  symbol: string,
  params: ts.NodeArray<ts.ParameterDeclaration>,
  generator: boolean,
  files: Record<string, string>,
  aliases: Record<string, string>,
): Scenario | undefined {
  if (!/^[a-zA-Z_]\w*$/.test(symbol) || !params.every((p) => ts.isIdentifier(p.name))) return
  const seeds = testSeeds(files, symbol)
  const callback = params.findIndex((p) => p.type && ts.isFunctionTypeNode(p.type))
  const ident =
    callback === params.length - 1 &&
    callback > 0 &&
    params[callback].type!.getText().includes('Promise<')
  if (!generator && !ident) return
  const count = generator ? params.findIndex((p) => !!p.initializer || !!p.questionToken) : callback
  const arity = count < 0 ? params.length : count
  if (!arity || arity > 4) return
  const names = params.slice(0, arity).map((p) => p.name.getText())
  const args = Array.from({ length: arity }, (_, i) => 'v' + i).join(',')
  const list = seeds.filter((row) => row.length >= arity).map((row) => row.slice(0, arity))
  if (generator && arity === 1 && params[0].type?.getText() === 'number')
    for (let n = 0; n <= 24; n++) list.push([n])
  // A promise-returning callback is replaced by a declared identity mock.
  // Restrict this to inputs whose literal prefix appeared in repository tests.
  if (!list.length) return
  const valid = list.filter((row) => row.every((x) => typeof x !== 'number' || Math.abs(x) <= 32))
  const inputs = [
    ...new Map(
      valid.map((row) => [JSON.stringify(row), Object.fromEntries(names.map((n, i) => [n, row[i]]))]),
    ).values(),
  ].slice(0, 32)
  if (!inputs.length) return
  const call = generator
    ? 'Array.from(' + symbol + '(' + args + '))'
    : symbol + '(' + args + ',async x=>x)'
  return {
    symbol,
    aliases,
    title:
      (generator
        ? 'Generator output, defaults for optional arguments'
        : 'Example arguments with an async identity callback') +
      (Object.keys(aliases).length ? ' · local exports bound by name' : ''),
    inputs,
    probe: 'function observe(' + args + '){return ' + call + '}',
  }
}
