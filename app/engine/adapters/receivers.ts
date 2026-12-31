import { recordShape } from './imported.ts'
import { halfSteps, boundaries, usesRounding } from './rounding.ts'
import ts from 'typescript'
import type { Atom } from '../types.ts'
import type { Scenario } from './scenarios.ts'
import type { Snapshot } from './contract.ts'

type Fields = Map<string, ts.TypeNode | ts.InterfaceDeclaration>
const simple = (s: string) =>
  /^[a-zA-Z_$][\w$]*$/.test(s) &&
  !['__proto__', 'constructor', 'prototype', 'observe', 'globalThis'].includes(s)
const numbers = [0, 1, 2, 10, 99, 100, 101, -1, 0.5, 1000]
const strings = [
  'one-two',
  'two words',
  'priceUSD',
  'A/B',
  '',
  'a',
  'USD',
  '0',
  'test',
  'a b',
  'x/y',
  '/start',
  'item?q=2',
]

// Choose actual members of unions. No assertion about all members follows,
// and opaque service objects have no fabricated implementation here.
export function witnesses(node?: ts.TypeNode, aliases: Fields = new Map(), depth = 0): Atom[] {
  if (!node || depth > 6) return []
  if (ts.isTemplateLiteralTypeNode(node)) {
    // Preserve the actual literal fragments and limit expansion before
    // materializing a cross product. No unmatched string is assumed valid.
    let values = [node.head.text]
    if (node.templateSpans.length > 4) return []
    for (const span of node.templateSpans) {
      const choices = witnesses(span.type, aliases, depth + 1).filter(
        (v) => typeof v === 'string' || typeof v === 'number',
      )
      if (!choices.length) return []
      values = values
        .flatMap((v) => choices.map((c) => v + c + span.literal.text))
        .filter((v) => v.length <= 80)
        .slice(0, 32)
    }
    return values
  }
  if (ts.isTypeReferenceNode(node) && node.typeArguments?.length === 1) {
    const mapped = aliases.get(node.typeName.getText())?.parent
    if (mapped && ts.isTypeAliasDeclaration(mapped) && mapped.typeParameters?.length === 1) {
      const param = mapped.typeParameters[0].name.text
      const body = mapped.type
      const first =
        ts.isIntersectionTypeNode(body) &&
        body.types.length === 2 &&
        ts.isTypeLiteralNode(body.types[1]) &&
        !body.types[1].members.length
          ? body.types[0]
          : body
      if (
        ts.isMappedTypeNode(first) &&
        first.typeParameter.constraint?.getText() === 'keyof ' + param &&
        first.type?.getText() === param + '[' + first.typeParameter.name.text + ']' &&
        !first.nameType
      )
        return witnesses(node.typeArguments[0], aliases, depth + 1)
    }
  }
  if (ts.isUnionTypeNode(node))
    return node.types
      .slice(0, 8)
      .flatMap((t) => witnesses(t, aliases, depth + 1))
      .slice(0, 32)
  if (ts.isParenthesizedTypeNode(node)) return witnesses(node.type, aliases, depth + 1)
  if (ts.isLiteralTypeNode(node)) {
    const v = node.literal
    if (ts.isStringLiteral(v) && v.text.length <= 80) return [v.text]
    if (ts.isNumericLiteral(v) && Number.isSafeInteger(Number(v.text))) return [Number(v.text)]
    if (v.kind === ts.SyntaxKind.TrueKeyword || v.kind === ts.SyntaxKind.FalseKeyword)
      return [v.kind === ts.SyntaxKind.TrueKeyword]
  }
  if (
    node.kind === ts.SyntaxKind.ObjectKeyword ||
    /^Iterable<(number|unknown|any)>$/.test(node.getText())
  )
    return [[], [0], [1, 2, 3], [-1, 0, 2]]
  if (node.kind === ts.SyntaxKind.BooleanKeyword) return [true, false]
  if (node.kind === ts.SyntaxKind.NumberKeyword) return numbers
  if (node.kind === ts.SyntaxKind.StringKeyword) return strings
  if (node.kind === ts.SyntaxKind.AnyKeyword || node.kind === ts.SyntaxKind.UnknownKeyword)
    return [0, 1, '', 'a', false, true, [], [0], [1, 2, 3]]
  if (/^(readonly )?(number\[\]|(?:Readonly)?Array<number>)$/.test(node.getText()))
    return [[], [0], [1, 2, 3], [-1, 0, 2]]
  if (ts.isTypeReferenceNode(node) && !node.typeArguments) {
    const t = aliases.get(node.typeName.getText())
    if (
      t &&
      !ts.isInterfaceDeclaration(t) &&
      !(ts.isTypeAliasDeclaration(t.parent) && t.parent.typeParameters)
    )
      return witnesses(t, aliases, depth + 1)
  }
  return []
}
function fields(file: ts.SourceFile) {
  const out: Fields = new Map()
  for (const s of file.statements) {
    if (ts.isTypeAliasDeclaration(s)) out.set(s.name.text, s.type)
    if (ts.isInterfaceDeclaration(s) && !s.heritageClauses && !s.typeParameters) out.set(s.name.text, s)
  }
  return out
}

const byFile = new WeakMap<ts.SourceFile, Fields>()
export function declaredInputs(p: ts.ParameterDeclaration) {
  if (!p.type) return []
  const file = p.getSourceFile()
  const aliases = byFile.get(file) ?? fields(file)
  byFile.set(file, aliases)
  if (ts.isFunctionLike(p.parent)) {
    const generic = p.parent.typeParameters?.find((t) => t.name.text === p.type!.getText())
    if (generic) return witnesses(generic.constraint, aliases)
  }
  return witnesses(p.type, aliases)
}

class Shape {
  aliases: Fields
  columns = new Map<string, Atom[]>()
  shape: ReturnType<typeof recordShape>
  round: boolean
  constructor(aliases: Fields, shape: ReturnType<typeof recordShape>, round = false) {
    this.shape = shape
    this.round = round
    this.aliases = aliases
  }
  axis(key: string, values: Atom[]) {
    // Bounded fan-out protects interactive jobs. A truncated signature would
    // call another interface, so reject the whole shape on any unknown field.
    if (
      !simple(key) ||
      !/^[a-zA-Z_]\w*$/.test(key) ||
      this.columns.has(key) ||
      !values.length ||
      this.columns.size >= 6
    )
      throw Error()
    const i = this.columns.size
    this.columns.set(
      key,
      this.round && values === numbers ? [...new Set([...values, ...halfSteps])] : values,
    )
    return 'p' + i
  }
  argument(key: string, t?: ts.TypeNode, init?: ts.Expression): string {
    const pool = witnesses(t, this.aliases)
    if (pool.length) return this.axis(key, pool)
    if (!t && init) {
      if (ts.isStringLiteral(init)) return this.axis(key, strings)
      if (ts.isNumericLiteral(init)) return this.axis(key, numbers)
      if ([ts.SyntaxKind.TrueKeyword, ts.SyntaxKind.FalseKeyword].includes(init.kind))
        return this.axis(key, [true, false])
    }
    if (!t) throw Error()
    const props = []
    for (const p of this.shape(t)) {
      if (!ts.isPropertySignature(p) || !ts.isIdentifier(p.name) || !simple(p.name.text)) throw Error()
      if (p.questionToken) continue
      props.push(
        JSON.stringify(p.name.text) +
          ':' +
          this.axis(key + '_' + p.name.text, witnesses(p.type, this.aliases)),
      )
    }
    if (!props.length) throw Error()
    return '{' + props.join(',') + '}'
  }
  args(params: readonly ts.ParameterDeclaration[], prefix = '') {
    const args = []
    for (const [i, p] of params.entries()) {
      if (p.dotDotDotToken || ts.isArrayBindingPattern(p.name)) throw Error()
      const name = ts.isIdentifier(p.name) ? p.name.text : 'input' + i
      if (p.questionToken) {
        if (params.slice(i).some((x) => !x.questionToken && !x.initializer)) throw Error()
        break
      }
      args.push(this.argument(prefix + name, p.type, p.initializer))
    }
    return args.join(',')
  }
  build(symbol: string, call: string, title: string): Scenario {
    if (!this.columns.size) throw Error()
    const names = [...this.columns.keys()]
    const axes = [...this.columns.values()]
    // Select evenly spaced indices without building the cross product.
    const size = axes.reduce((n, a) => n * a.length, 1)
    const count = Math.min(size, 64)
    let inputs = Array.from({ length: count }, (_, i) => {
      let j = Math.floor((i * size) / count)
      return Object.fromEntries(
        names.map((k, t) => {
          const v = axes[t][j % axes[t].length]
          j = Math.floor(j / axes[t].length)
          return [k, v]
        }),
      )
    })
    if (this.round) {
      const domains = Object.fromEntries(names.map((k, i) => [k, { values: axes[i] }]))
      inputs = boundaries(
        domains,
        inputs.map((row) => names.map((k) => row[k])),
        64,
      ).map((row) => Object.fromEntries(names.map((k, i) => [k, row[i]])))
    }
    return {
      symbol,
      title,
      inputs,
      probe: 'function observe(' + names.map((_, i) => 'p' + i).join(',') + '){return ' + call + '}',
    }
  }
}

// Construct a fresh receiver per observation. Match declaration shape on
// both sides before compiling, then require actual entry with the trace probe.
export function proposals(snapshot: Snapshot, targets: Set<string>) {
  const out = new Map<string, Scenario>()
  const src = snapshot.files[snapshot.path]
  if (!src) return out
  const file = ts.createSourceFile(snapshot.path, src, ts.ScriptTarget.ES2022, true)
  const aliases = fields(file)
  const resolve = recordShape(snapshot, file)
  for (const node of file.statements) {
    if (
      ts.isClassDeclaration(node) &&
      node.name &&
      simple(node.name.text) &&
      !node.heritageClauses?.some((c) => c.token === ts.SyntaxKind.ExtendsKeyword) &&
      !node.typeParameters
    ) {
      const name = node.name.text
      const ctor = node.members.find((m) => ts.isConstructorDeclaration(m) && m.body) as
        ts.ConstructorDeclaration | undefined
      for (const m of node.members) {
        if (!m.name || !ts.isIdentifier(m.name) || !simple(m.name.text)) continue
        const symbol = name + '.' + m.name.text
        if (!targets.has(symbol) || !ts.canHaveModifiers(m)) continue
        const mods = ts.getModifiers(m) ?? []
        if (
          mods.some((x) =>
            [
              ts.SyntaxKind.PrivateKeyword,
              ts.SyntaxKind.ProtectedKeyword,
              ts.SyntaxKind.AbstractKeyword,
            ].includes(x.kind),
          )
        )
          continue
        const getter = ts.isGetAccessorDeclaration(m)
        const fn =
          ts.isMethodDeclaration(m) || getter
            ? m
            : ts.isPropertyDeclaration(m) && m.initializer && ts.isArrowFunction(m.initializer)
              ? m.initializer
              : undefined
        if (!fn?.body) continue
        try {
          const stat = mods.some((x) => x.kind === ts.SyntaxKind.StaticKeyword)
          const shape = new Shape(aliases, resolve, usesRounding(fn.body.getText()))
          const receiver = stat
            ? name
            : 'new ' + name + '(' + shape.args(ctor?.parameters ?? [], 'initial_') + ')'
          const args = getter ? '' : '(' + shape.args(fn.parameters) + ')'
          out.set(
            symbol,
            shape.build(
              symbol,
              receiver + '.' + m.name.text + args,
              stat
                ? 'Static method with generated arguments'
                : 'Fresh ' + name + ' per call with generated arguments',
            ),
          )
        } catch {
          /* The caller keeps the original reason on an unsupported shape. */
        }
      }
    }
    const d =
      ts.isVariableStatement(node) && node.declarationList.declarations.length === 1
        ? node.declarationList.declarations[0]
        : undefined
    const fn = ts.isFunctionDeclaration(node)
      ? node
      : d?.initializer && ts.isArrowFunction(d.initializer)
        ? d.initializer
        : undefined
    const symbol = (fn?.name ?? d?.name)?.getText()
    if (!fn?.body || !symbol || !simple(symbol) || !targets.has(symbol)) continue
    try {
      const shape = new Shape(aliases, resolve, usesRounding(fn.body.getText()))
      const call = symbol + '(' + shape.args(fn.parameters) + ')'
      out.set(
        symbol,
        shape.build(symbol, call, 'Generated from declared argument types. Optional fields omitted'),
      )
    } catch {
      /* Keep missing fields visible rather than calling a partial object. */
    }
  }
  return out
}
