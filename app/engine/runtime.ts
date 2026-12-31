import ts from 'typescript'
import { getQuickJS } from 'quickjs-emscripten'
import type { Atom, Domain } from './types.ts'
const vm = await getQuickJS()
export type Param = { name: string; kind: string; allowed?: Atom[] }
export type Program = { name: string; params: Param[]; js: string; thresholds: number[] }
function requireShape(ok: unknown, msg: string): asserts ok {
  if (!ok) throw new Error(msg)
}
function identifier(node: ts.Node): string {
  requireShape(
    ts.isIdentifier(node) &&
      /^[a-zA-Z_][\w]*$/.test(node.getText()) &&
      ![
        'Math',
        'undefined',
        'Object',
        'Infinity',
        'NaN',
        '__proto__',
        'arguments',
        'constructor',
        'prototype',
        'JSON',
        'Number',
        'Error',
      ].includes(node.text),
    'Use simple named parameters and local variables.',
  )
  return node.text
}
function param(p: ts.ParameterDeclaration): Param {
  const name = identifier(p.name)
  requireShape(
    (!p.initializer || ts.isNumericLiteral(p.initializer)) &&
      !p.dotDotDotToken &&
      !p.questionToken &&
      !p.modifiers,
    'Optional, default and rest arguments are outside this comparison.',
  )
  if (!p.type && p.initializer) return { name, kind: 'number' }
  const t = p.type
  requireShape(t, 'Add explicit number, boolean, string or literal-union types to every argument.')
  if (ts.isUnionTypeNode(t)) {
    const allowed = t.types.map((n) => {
      requireShape(ts.isLiteralTypeNode(n), 'Only literal unions are supported.')
      const l = n.literal
      if (ts.isStringLiteral(l)) return l.text
      if (ts.isNumericLiteral(l)) return Number(l.text)
      throw Error('Use a union of strings or numbers.')
    })
    requireShape(
      allowed.every((x) => typeof x === typeof allowed[0]),
      'Mixed union types are unsupported.',
    )
    return { name, kind: typeof allowed[0], allowed }
  }
  if (/^(readonly )?(number|T)\[\]$/.test(t.getText())) return { name, kind: 'array' }
  const kind = t.getText()
  requireShape(
    ['number', 'boolean', 'string'].includes(kind),
    name + ' has type ' + kind + '. Objects and external types need a reviewed mapping.',
  )
  return { name, kind }
}
const operators = new Set([
  '+',
  '-',
  '*',
  '/',
  '%',
  '**',
  '===',
  '!==',
  '==',
  '!=',
  '>',
  '>=',
  '<',
  '<=',
  '&&',
  '||',
  '??',
])
const math = new Set(['round', 'floor', 'ceil', 'trunc', 'abs', 'min', 'max', 'sign', 'sqrt', 'pow'])
// A single closed unit is essential. Extracting declarations by name alone
// would lose dependencies, initialization order and observable side effects.
export function parse(source: string): Program {
  requireShape(
    typeof source === 'string' && source.length <= 16000,
    'Use one function under 16,000 characters.',
  )
  const file = ts.createSourceFile('rule.ts', source, ts.ScriptTarget.ES2022, true, ts.ScriptKind.TS)
  const errors = (file as unknown as { parseDiagnostics: ts.Diagnostic[] }).parseDiagnostics
  if (errors.length) throw Error(ts.flattenDiagnosticMessageText(errors[0].messageText, ' '))
  const item = file.statements[0]
  requireShape(
    file.statements.length === 1 && (ts.isFunctionDeclaration(item) || ts.isVariableStatement(item)),
    'Paste one standalone function or const arrow. Imports, classes and extra statements are unsupported.',
  )
  requireShape(
    item.modifiers?.every((m) => m.kind === ts.SyntaxKind.ExportKeyword) ?? true,
    'Only a named, synchronous function may be exported.',
  )
  let fn: ts.FunctionDeclaration | ts.ArrowFunction, name: string
  if (ts.isFunctionDeclaration(item)) {
    requireShape(item.name && item.body && !item.asteriskToken, 'Expected a named function with a body.')
    name = identifier(item.name)
    fn = item
  } else {
    const d = item.declarationList.declarations[0]
    requireShape(
      item.declarationList.declarations.length === 1 &&
        item.declarationList.flags & ts.NodeFlags.Const &&
        d.initializer &&
        ts.isArrowFunction(d.initializer) &&
        !d.initializer.modifiers,
      'Use a const arrow function.',
    )
    name = identifier(d.name)
    fn = d.initializer
  }
  requireShape(
    (!fn.typeParameters || (fn.typeParameters.length === 1 && fn.typeParameters[0].getText() === 'T')) &&
      fn.body &&
      fn.parameters.length > 0 &&
      fn.parameters.length <= 6,
    'Use one to six primitive parameters without generics.',
  )
  const params = fn.parameters.map(param),
    names = new Set(params.map((p) => p.name))
  requireShape(names.size === params.length, 'Parameter names must be unique.')
  const thresholds: number[] = []
  let nodes = 0
  function inspect(n: ts.Node, allowed: Set<string>, depth = 0): void {
    requireShape(
      ++nodes < 350 && depth < 32,
      'Function is too complex. Reduce nesting or split the operation.',
    )
    const visit = (child: ts.Node) => inspect(child, allowed, depth + 1)
    if (ts.isBlock(n)) {
      const local = new Set(allowed)
      for (const child of n.statements) inspect(child, local, depth + 1)
      return
    }
    if (
      ts.isThrowStatement(n) &&
      ts.isNewExpression(n.expression) &&
      n.expression.expression.getText() === 'Error' &&
      n.expression.arguments?.length === 1 &&
      ts.isStringLiteral(n.expression.arguments[0])
    )
      return
    if (
      ts.isCallExpression(n) &&
      n.expression.getText() === 'Number.isInteger' &&
      n.arguments.length === 1
    )
      return visit(n.arguments[0])
    if (ts.isElementAccessExpression(n)) {
      visit(n.expression)
      visit(n.argumentExpression)
      return
    }
    if (ts.isPropertyAccessExpression(n) && n.name.text === 'length') return visit(n.expression)
    if (
      ts.isCallExpression(n) &&
      ts.isPropertyAccessExpression(n.expression) &&
      n.expression.name.text === 'slice'
    ) {
      visit(n.expression.expression)
      n.arguments.forEach(visit)
      return
    }
    if (ts.isForOfStatement(n) || ts.isForStatement(n)) {
      requireShape(
        n.initializer &&
          ts.isVariableDeclarationList(n.initializer) &&
          n.initializer.declarations.length === 1,
        'Use a simple array loop.',
      )
      const d = n.initializer.declarations[0],
        key = identifier(d.name),
        local = new Set(allowed)
      requireShape(!local.has(key), 'Loop names must be unique.')
      local.add(key)
      if (ts.isForOfStatement(n)) {
        requireShape(!d.initializer && !n.awaitModifier, 'Expected a synchronous loop.')
        visit(n.expression)
      } else {
        requireShape(
          d.initializer?.getText() === '0' &&
            n.condition &&
            ts.isBinaryExpression(n.condition) &&
            n.condition.left.getText() === key &&
            n.condition.operatorToken.kind === ts.SyntaxKind.LessThanToken &&
            ts.isPropertyAccessExpression(n.condition.right) &&
            n.condition.right.name.text === 'length' &&
            n.incrementor?.getText() === key + '++',
          'Only forward array loops are supported.',
        )
        visit(n.condition.right)
      }
      return inspect(n.statement, local, depth + 1)
    }
    if (
      ts.isExpressionStatement(n) &&
      ts.isBinaryExpression(n.expression) &&
      n.expression.operatorToken.kind === ts.SyntaxKind.PlusEqualsToken &&
      ts.isIdentifier(n.expression.left)
    ) {
      visit(n.expression.left)
      visit(n.expression.right)
      return
    }
    if (
      ts.isVariableStatement(n) &&
      !n.modifiers &&
      n.declarationList.flags & (ts.NodeFlags.Const | ts.NodeFlags.Let)
    ) {
      for (const decl of n.declarationList.declarations) {
        const key = identifier(decl.name)
        requireShape(
          !allowed.has(key) && decl.initializer,
          'Use distinct local constants with initializers.',
        )
        visit(decl.initializer)
        allowed.add(key)
      }
      return
    }
    if (ts.isReturnStatement(n) && n.expression) return visit(n.expression)
    if (ts.isIfStatement(n)) {
      visit(n.expression)
      inspect(n.thenStatement, new Set(allowed), depth + 1)
      if (n.elseStatement) inspect(n.elseStatement, new Set(allowed), depth + 1)
      return
    }
    if (ts.isConditionalExpression(n)) {
      visit(n.condition)
      visit(n.whenTrue)
      visit(n.whenFalse)
      return
    }
    if (ts.isParenthesizedExpression(n)) return visit(n.expression)
    if (ts.isBinaryExpression(n) && operators.has(n.operatorToken.getText())) {
      visit(n.left)
      visit(n.right)
      return
    }
    if (
      ts.isPrefixUnaryExpression(n) &&
      [ts.SyntaxKind.MinusToken, ts.SyntaxKind.PlusToken, ts.SyntaxKind.ExclamationToken].includes(
        n.operator,
      )
    ) {
      visit(n.operand)
      return
    }
    if (
      ts.isCallExpression(n) &&
      ts.isPropertyAccessExpression(n.expression) &&
      n.expression.expression.getText() === 'Math' &&
      math.has(n.expression.name.text) &&
      !n.questionDotToken &&
      !n.typeArguments
    ) {
      n.arguments.forEach(visit)
      return
    }
    if (ts.isNumericLiteral(n)) {
      thresholds.push(Number(n.text))
      return
    }
    if (
      ts.isStringLiteral(n) ||
      n.kind === ts.SyntaxKind.TrueKeyword ||
      n.kind === ts.SyntaxKind.FalseKeyword
    )
      return
    if (ts.isIdentifier(n) && allowed.has(identifier(n))) return
    throw Error(
      'Line ' +
        (file.getLineAndCharacterOfPosition(n.getStart()).line + 1) +
        ': ' +
        ts.SyntaxKind[n.kind] +
        ' is outside the pure-function subset. Use constants, comparisons, arithmetic, Math rounding and returns.',
    )
  }
  inspect(fn.body, names)
  const js = ts
    .transpileModule(source, {
      compilerOptions: {
        target: ts.ScriptTarget.ES2022,
        module: ts.ModuleKind.ESNext,
        removeComments: true,
      },
    })
    .outputText.replace(/^export\s+/, '')
  return { params, name, js, thresholds }
}

// QuickJS runs in WebAssembly with no host bindings. The limits apply even
// to an accepted input. Never evaluate repository text with Node or a shell.
export function evaluate(program: Program, points: Atom[][]): Atom[] {
  const ctx = vm.newContext()
  const until = Date.now() + 1200
  ctx.runtime.setMemoryLimit(24 * 1024 * 1024)
  ctx.runtime.setMaxStackSize(256 * 1024)
  ctx.runtime.setInterruptHandler(() => Date.now() > until)
  try {
    // Decode large input grids as data. Compiling thousands of separate
    // array literals spends the interrupt budget before the first call.
    const result =
      ctx.evalCode(`"use strict";\n${program.js}\nJSON.stringify(JSON.parse(${JSON.stringify(JSON.stringify(points))}).map(p=>{
 let out;
 try {out=${program.name}(...p)} catch(e){if(e instanceof Error&&e.name==="Error"&&e.message.length<=80)return {threw:e.message}; throw e}
 if(Array.isArray(out)&&out.length<=64&&out.every(x=>Number.isFinite(x)&&!Object.is(x,-0)))return out;
 if(typeof out==="number"&&(!Number.isFinite(out)||Object.is(out,-0)) ||
 !["number","boolean","string"].includes(typeof out) ||
 typeof out==="string" && out.length>80) throw Error("Unsupported return");
 return out;
 }))`)
    if (result.error) {
      result.error.dispose()
      throw Error(
        'Execution stopped. Check for missing returns, non-finite numbers, negative zero, large strings or a resource limit.',
      )
    }
    const text = ctx.getString(result.value)
    result.value.dispose()
    return JSON.parse(text)
  } finally {
    ctx.dispose()
  }
}

export function domainFor(param: Param, provided?: Domain): Domain {
  const d =
    provided ??
    (param.allowed
      ? { values: param.allowed }
      : param.kind === 'array'
        ? { values: [[], [0], [1, 2, 3], [-1, 0, 1]] }
        : param.kind === 'boolean'
          ? { values: [false, true] }
          : param.kind === 'string'
            ? { values: ['', 'basic', 'premium'] }
            : { min: 0, max: 1000 })
  requireShape(d && typeof d === 'object', 'Provide a range or list for ' + param.name)
  if ('values' in d) {
    requireShape(
      Array.isArray(d.values) &&
        d.values.length >= 1 &&
        d.values.length <= 64 &&
        new Set(d.values.map((x) => JSON.stringify(x))).size === d.values.length &&
        d.values.every(
          (x) =>
            (param.kind === 'array'
              ? Array.isArray(x) &&
                x.length <= 64 &&
                x.every((n) => Number.isFinite(n) && !Object.is(n, -0))
              : typeof x === param.kind) &&
            (!param.allowed || param.allowed.includes(x)) &&
            (typeof x !== 'string' || x.length <= 80) &&
            (typeof x !== 'number' || (Number.isFinite(x) && !Object.is(x, -0))),
        ),
      'Use 1–64 distinct, correctly typed values for ' + param.name,
    )
    return { values: d.values }
  }
  requireShape(
    !param.allowed &&
      param.kind === 'number' &&
      Number.isSafeInteger(d.min) &&
      Number.isSafeInteger(d.max) &&
      d.max >= d.min &&
      Number.isSafeInteger(d.max - d.min + 1),
    'Set an ordered safe integer range for ' + param.name,
  )
  return { min: d.min, max: d.max }
}
