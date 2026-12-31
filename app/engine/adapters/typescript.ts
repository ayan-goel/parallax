import { literalChoices } from './choices.ts'
import { testCases } from './cases.ts'
import { halfSteps, boundaries, usesRounding } from './rounding.ts'
import { literalCalls } from './literalCalls.ts'
import { numericSource } from './numeric.ts'
import { proposals, declaredInputs } from './receivers.ts'
import { structural, collectionFixtures } from './structural.ts'
import { traceChildren } from './trace.ts'
import { inferredScenario, selfBindings, testSeeds } from './mining.ts'
import { applyScenario } from './scenarios.ts'
import { proveEqual } from './proof.ts'
// Discover changes without executing the module. Keep anonymous, nested,
// added and removed functions in the denominator even without a usable call.
import ts from 'typescript'
import { declarationSlice } from './slice.ts'
import type { Finding, Job, Scan, Adapter } from './contract.ts'
import { comparable, compileOperation, replayModule } from './module.ts'
import { analyze, summarize } from '../analyze.ts'
import type { Domain, Atom } from '../types.ts'

type FunctionInfo = {
  body: [number, number, boolean]
  symbol: string
  source: string
  line: number
  standalone: boolean
  parameters: ts.NodeArray<ts.ParameterDeclaration>
  async: boolean
  generator: boolean
  defaultExport: boolean
  dynamicStep?: boolean
}
export function inventory(path: string, text: string) {
  if (text.length > 240000) throw Error('File exceeds the inspection budget.')
  const file = ts.createSourceFile(path, text, ts.ScriptTarget.ES2022, true)
  if ((file as unknown as { parseDiagnostics: unknown[] }).parseDiagnostics.length)
    throw Error('Cannot parse this TypeScript revision.')
  const results = new Map<string, FunctionInfo>()
  function visit(n: ts.Node, scope: string) {
    // A generated zero or reversed step can prevent progress and exhaust
    // the guest. Keep dynamic additive strides out of automatic grids.
    if (ts.isForStatement(n) && n.incrementor && ts.isBinaryExpression(n.incrementor)) {
      const step = n.incrementor
      const owner = results.get(scope.slice(0, -1))
      if (
        owner &&
        ['+=', '-='].includes(step.operatorToken.getText()) &&
        (!ts.isNumericLiteral(step.right) || Number(step.right.text) === 0)
      ) {
        // Bounded generator probes omit every optional argument. Allow
        // only a positive literal default moving toward an upper bound.
        const value = owner.parameters.find(
          (p) => p.name.getText() === step.right.getText(),
        )?.initializer
        const fixed =
          owner.generator &&
          value &&
          ts.isNumericLiteral(value) &&
          Number(value.text) > 0 &&
          step.operatorToken.getText() === '+=' &&
          n.condition &&
          ts.isBinaryExpression(n.condition) &&
          n.condition.left.getText() === step.left.getText() &&
          ['<', '<='].includes(n.condition.operatorToken.getText())
        if (!fixed) owner.dynamicStep = true
      }
    }
    let next = scope
    if (ts.isClassDeclaration(n)) next = scope + (n.name?.text ?? 'class') + '.'
    if (ts.isFunctionLike(n) && 'body' in n && n.body) {
      const variable = ts.isVariableDeclaration(n.parent) ? n.parent : undefined
      const defaultExport =
        ts.isExportAssignment(n.parent) && !n.parent.isExportEquals && ts.isSourceFile(n.parent.parent)
      const stem = path
        .split('/')
        .at(-1)!
        .replace(/\.[cm]?tsx?$/, '')
        .replace(/[^a-zA-Z0-9_$]/g, '_')
      const callbackName =
        scope &&
        ts.isCallExpression(n.parent) &&
        n.parent.expression.getText() === 'useCallback' &&
        n.parent.arguments[0] === n &&
        ts.isVariableDeclaration(n.parent.parent)
          ? n.parent.parent.name.getText()
          : undefined
      const label =
        n.name?.getText() ??
        callbackName ??
        variable?.name.getText() ??
        (defaultExport ? stem : undefined) ??
        (ts.isPropertyAssignment(n.parent) || ts.isPropertyDeclaration(n.parent)
          ? n.parent.name.getText()
          : undefined) ??
        (ts.isConstructorDeclaration(n) ? 'constructor' : 'callback')
      const name = scope + label
      let symbol = name
      for (let i = 2; results.has(symbol); i++) symbol = name + ' #' + i
      next = symbol + '.'
      const root = variable?.parent.parent ?? n
      const standalone =
        (defaultExport || (ts.isSourceFile(root.parent) && !!(variable || n.name))) &&
        /^[a-zA-Z_$][\w$]*$/.test(symbol)
      const source =
        variable && ts.isVariableStatement(root) && root.declarationList.declarations.length === 1
          ? root.getText()
          : n.getText()
      results.set(symbol, {
        defaultExport,
        // Never expand a synthetic ten-thousand-year schedule. A bounded
        // projection or a protected fixture can still exercise this case.
        dynamicStep:
          /\.push\s*\(/.test(source) &&
          /\b(?:for|while)\s*\(/.test(source) &&
          /\b(?:(?:loan)?tenure(?:in)?(?:months|years)?|totalmonths|loanterm|periods)\b/i.test(source),
        body: [n.body.getStart(), n.body.end, ts.isBlock(n.body)],
        symbol,
        source,
        line: file.getLineAndCharacterOfPosition(n.getStart()).line + 1,
        standalone,
        parameters: n.parameters,
        async: !!n.modifiers?.some((m) => m.kind === ts.SyntaxKind.AsyncKeyword),
        generator: 'asteriskToken' in n && !!n.asteriskToken,
      })
    }
    ts.forEachChild(n, (child) => visit(child, next))
  }
  visit(file, '')
  return results
}
function argumentsFor(f: FunctionInfo, snapshot: Job['base']) {
  const axes: Record<string, Domain> = {}
  const numbers = [-1, 0, 1, 2, 3, 10, 99, 100, 101, 1000, 0.5, 1.25, 3.1, 10000, 10001]
  for (const m of f.source.matchAll(/\b\d[\d_]{0,9}\b/g)) {
    const x = Number(m[0].replaceAll('_', ''))
    if (Number.isSafeInteger(x)) numbers.push(x - 1, x, x + 1)
  }
  for (const p of f.parameters) {
    if (!ts.isIdentifier(p.name) || p.dotDotDotToken)
      throw Error('Destructuring or rest parameters need a fixture.')
    const key = p.name.text,
      t = p.type?.getText() ?? ''
    if (!/^[\w$]+$/.test(key) || ['__proto__', 'constructor', 'prototype'].includes(key))
      throw Error('Unsupported parameter name.')
    const declared = declaredInputs(p)
    const choices = p.type && ts.isTypeReferenceNode(p.type) ? literalChoices(p.type, snapshot) : []
    let values: Atom[]
    if (t === 'number' || (p.initializer && ts.isNumericLiteral(p.initializer)))
      values = [...new Set(numbers)].slice(0, 32)
    else if (t === 'bigint')
      values = [
        '0',
        '1',
        '-1',
        '2',
        '3',
        '10',
        '100',
        '-100',
        '1000',
        '9007199254740993',
        '-9007199254740993',
      ].map((bigint) => ({ bigint }))
    else if (t === 'Date') values = [0, 946684800000, 1704153600000, 1709208000000]
    else if (t === 'boolean' || (p.initializer && ['true', 'false'].includes(p.initializer.getText())))
      values = [false, true]
    else if (t === 'string' || (p.initializer && ts.isStringLiteral(p.initializer)))
      values = [
        '',
        'a',
        'usd',
        'USD',
        '0',
        'test',
        '1.25',
        '2020-01-01',
        'YYYY-MM-DD',
        'HH:mm:ss',
        'Z',
        'ZZ',
        'YYYY',
        'D',
        '[a]',
      ]
    else if (
      /^(readonly )?(number|T)\[\]$/.test(t) ||
      (ts.isFunctionLike(p.parent) &&
        p.parent.typeParameters?.some(
          (v) =>
            !v.constraint && (t === v.name.text + '[]' || t === 'ReadonlyArray<' + v.name.text + '>'),
        ))
    )
      values = [[], [0], [1], [1, 2, 3], [-1, 0, 2], [0.1, 0.2]]
    else if (
      p.type &&
      ts.isUnionTypeNode(p.type) &&
      p.type.types.every((q) => ts.isLiteralTypeNode(q) && ts.isStringLiteral(q.literal))
    )
      values = p.type.types.map((q) => ((q as ts.LiteralTypeNode).literal as ts.StringLiteral).text)
    else if (
      ts.isFunctionLike(p.parent) &&
      p.parent.typeParameters?.some((v) => !v.constraint && v.name.text === t)
    )
      values = [0, 1, '', 'a', false, true, [], [1, 2]]
    else if (choices.length) values = choices
    else if (declared.length) values = declared
    else if (p.initializer || p.questionToken) {
      if (f.parameters.slice(f.parameters.indexOf(p)).some((q) => !q.questionToken && !q.initializer))
        throw Error('Required inputs follow an unsupported optional argument.')
      break
    } else
      throw Error(
        'Supply a concrete fixture for ' + key + ' (' + (t.slice(0, 55) || 'unknown type') + ').',
      )
    axes[key] = { values }
  }
  if (!Object.keys(axes).length || Object.keys(axes).length > 6)
    throw Error('Needs one to six generatable arguments.')
  return axes
}
function samples(axes: Record<string, Domain>) {
  const lists = Object.values(axes).map((d) => ('values' in d ? d.values : []))
  const total = lists.reduce((a, b) => a * b.length, 1)
  // Deterministic mixed-radix indexing keeps every test reproducible while
  // avoiding a Cartesian allocation for a wide function.
  return Array.from({ length: Math.min(256, total) }, (_, i) => {
    let index = total <= 256 ? i : Math.floor((i * total) / 256)
    return lists.map((values) => {
      const value = values[index % values.length]
      index = Math.floor(index / values.length)
      return value
    })
  })
}

async function scan(job: Job): Promise<Scan> {
  const path = job.head.path,
    findings: Finding[] = [],
    comparisons: Scan['comparisons'] = [],
    gaps: string[] = []
  const before = inventory(job.base.path, job.base.files[job.base.path] ?? '')
  const after = inventory(path, job.head.files[path] ?? '')
  const traces: Array<() => Promise<void>> = []
  let attempted = 0
  for (const symbol of new Set([...before.keys(), ...after.keys()])) {
    const a = before.get(symbol),
      b = after.get(symbol)
    if (a?.source === b?.source && !job.watch?.includes(symbol)) continue
    const finding: Finding = {
      language: 'typescript',
      path,
      symbol,
      line: (b ?? a)!.line,
      tier: 'unchecked',
      reason: '',
    }
    findings.push(finding)
    try {
      if (job.scenarios?.some((s) => s.symbol === symbol))
        throw Error('A protected fixture is required.')
      if (!a || !b)
        throw Error(
          !a ? 'Added function. No prior implementation.' : 'Removed function. No new implementation.',
        )
      if (a.dynamicStep || b.dynamicStep)
        throw Error('The loop step or schedule length needs a bounded example before replay.')
      if (!a.standalone || !b.standalone) throw Error('Needs an enclosing instance or callback fixture.')
      if (a.defaultExport !== b.defaultExport) throw Error('The export binding changed.')
      if (a.async || b.async) throw Error('Async dependencies need a recorded environment.')
      if (a.generator || b.generator) throw Error('A generator needs an iteration and stop policy.')
      const domains = argumentsFor(b, job.head)
      if (++attempted > 12) throw Error('Per-file execution budget exhausted.')
      const rounding = usesRounding(a.source) || usesRounding(b.source)
      const seeds = testSeeds(job.head.files, symbol)
      for (const [i, key] of Object.keys(domains).entries()) {
        const d = domains[key]
        if ('values' in d) {
          const additions = seeds
            .map((r) => r[i])
            .filter(
              (v) =>
                v !== undefined &&
                typeof v === typeof d.values[0] &&
                Array.isArray(v) === Array.isArray(d.values[0]),
            )
          const values = [
            ...d.values,
            ...(rounding && d.values.every((v) => typeof v === 'number') ? halfSteps : []),
            ...additions,
          ]
          if (typeof values[0] === 'string')
            for (const value of d.values)
              for (const match of String(value).matchAll(/([a-zA-Z])\1+/g))
                for (let n = 1; n <= match[0].length; n++) values.push(match[1].repeat(n))
          d.values = [...new Map(values.map((v) => [JSON.stringify(v), v])).values()].slice(0, 64)
        }
      }
      const params = Object.keys(domains)
      if (JSON.stringify(Object.keys(argumentsFor(a, job.base))) !== JSON.stringify(params))
        throw Error('Parameter mapping changed.')
      const pair = { path, before: a.source, after: b.source, options: { domains } }
      let result: import('../types.ts').Result | undefined, runner
      if (
        job.base.files[job.base.path]?.trim() === a.source &&
        job.head.files[path]?.trim() === b.source
      ) {
        try {
          result = analyze(a.source, b.source, { domains })
        } catch {
          /* A closed module can still be evaluated in the sandbox below. */
        }
      }
      if (!result) {
        const proposed = rounding ? boundaries(domains, samples(domains), 256) : samples(domains)
        async function build(snapshot: Job['base'], f: FunctionInfo, isolated: boolean) {
          const bigints = f.parameters.flatMap((p, i) => (p.type?.getText() === 'bigint' ? [i] : []))
          const dates = f.parameters.flatMap((p, i) => (p.type?.getText() === 'Date' ? [i] : []))
          if (isolated) {
            if (f.defaultExport) throw Error()
            const source = declarationSlice(snapshot.path, snapshot.files[snapshot.path], symbol)
            snapshot = { path: snapshot.path, files: { [snapshot.path]: source } }
          }
          return {
            ...(await compileOperation(snapshot, symbol, params, undefined, undefined, f.defaultExport)),
            dates,
            bigints,
            isolated,
          }
        }
        async function both(isolated: boolean) {
          const left = await build(job.base, a!, isolated)
          const right = await build(job.head, b!, isolated)
          return { left, right, ...comparable(left, right, proposed) }
        }
        // Compare under one environment. A module link or initialization
        // failure permits only a labeled comparison of both closed slices.
        const paired = await both(false).catch(async (error) => {
          if (
            !/^(Dependency unavailable|Missing module|Module initialization failed)/.test(error.message)
          )
            throw error
          try {
            return await both(true)
          } catch {
            throw error
          }
        })
        const { left, points, old, next, skipped } = paired
        runner = paired.right
        runner.numericSource = numericSource(job.head.files[path], b.source)
        if (
          old.every((v) => typeof v === 'object' && 'threw' in v) ||
          next.every((v) => typeof v === 'object' && 'threw' in v)
        )
          throw Error('Every input raised an error. Provide representative inputs.')
        result = summarize(symbol, domains, points, old, next, proposed.length, 'plain')
        if (job.baseline)
          result.mapRows = points.map((point, i) => ({
            input: Object.fromEntries(params.map((name, j) => [name, point[j]])),
            before: old[i],
            after: next[i],
          }))
        if (skipped.length) {
          result.omitted = skipped.map(({ point, before, after }) => ({
            input: Object.fromEntries(params.map((name, i) => [name, point[i]])),
            before,
            after,
          }))
          const example = result.omitted[0].input
          const message =
            skipped.length +
            ' of ' +
            proposed.length +
            ' generated inputs could not be compared because at least one result was unsupported. First omitted input ' +
            JSON.stringify(example) +
            '.'
          result.gaps = [message]
          gaps.push(path + ' · ' + symbol + ' · ' + message)
        }
        const isolated = !!runner.isolated,
          dates = runner.dates ?? []
        if (
          !runner.bigints.length &&
          !b.defaultExport &&
          (left.isolated === runner.isolated || !!left.isolated === isolated)
        )
          traces.push(() =>
            traceChildren(
              job,
              { findings, comparisons, gaps },
              symbol,
              points,
              params,
              old,
              next,
              isolated,
              dates,
            ),
          )
      }
      if (!runner && !job.baseline) await proveEqual(a.source, b.source, result)
      result.sampled = true
      finding.tier = result.proof ? 'proven' : 'tested'
      finding.reason =
        result.checked +
        ' generated comparisons. ' +
        (result.exhaustive ? '' : result.gaps.join(' ') + ' ') +
        (runner?.isolated ? 'Isolated declarations only. Module initialization excluded. ' : '') +
        'Other inputs remain unchecked.'
      comparisons.push({ ...pair, result, runner })
    } catch (e) {
      finding.reason = (e as Error).message.slice(0, 240)
    }
  }
  if (!findings.length)
    gaps.push(
      path +
        ' · No changed function body identified. Check types, exports, globals and dependency effects separately.',
    )
  for (const trace of traces) await trace()
  const report = { findings, comparisons, gaps }
  const leftAliases = selfBindings(job.base),
    rightAliases = selfBindings(job.head)
  for (const s of (job.scenarios ?? []).slice(0, 8)) {
    try {
      await applyScenario(job, s, report)
    } catch (e) {
      gaps.push(s.symbol + ' · ' + (e as Error).message.slice(0, 200))
    }
  }
  if (JSON.stringify(leftAliases) === JSON.stringify(rightAliases)) {
    for (const f of findings.filter((v) => v.tier === 'unchecked').slice(0, 12)) {
      const a = before.get(f.symbol),
        b = after.get(f.symbol)
      if (
        !a?.standalone ||
        !b?.standalone ||
        a.dynamicStep ||
        b.dynamicStep ||
        job.scenarios?.some((s) => s.symbol === f.symbol)
      )
        continue
      const suggested = inferredScenario(
        f.symbol,
        b.parameters,
        b.generator,
        job.head.files,
        leftAliases,
      )
      if (suggested)
        try {
          await applyScenario(job, suggested, report)
        } catch {
          /* Preserve the original gap when the probe fails. */
        }
    }
  }
  if (findings.some((f) => f.tier === 'unchecked')) {
    const generated = [...structural(job), ...collectionFixtures(job)]
    const targets = new Map(generated.map((g) => [g.symbol, g]))
    for (const g of generated) {
      for (const child of findings)
        if (child.symbol.startsWith(g.symbol + '.') && !targets.has(child.symbol)) {
          targets.set(child.symbol, { ...g, symbol: child.symbol })
        }
    }
    for (const recipe of [...targets.values()].slice(0, 6)) {
      if (job.scenarios?.some((s) => s.symbol === recipe.symbol)) continue
      try {
        await applyScenario(job, recipe, report)
      } catch {
        /* Failed generated fixtures leave their original gap. */
      }
    }
  }
  const unresolved = new Set(
    findings
      .filter(
        (f) =>
          f.tier === 'unchecked' &&
          !job.scenarios?.some((s) => s.symbol === f.symbol) &&
          before.has(f.symbol) &&
          after.has(f.symbol),
      )
      .map((f) => f.symbol),
  )
  if (unresolved.size) {
    // Select structured arguments from the base only. Changed tests cannot
    // replace the protected fixture or choose the observed operation.
    // A separate budget of ten recorded test probes can reach operations
    // outside the first twelve generated grids. Do not enlarge either grid.
    const overBudget = findings.filter((f) => f.reason.startsWith('Per-file')).map((f) => f.symbol)
    const grid = new Set([...unresolved].filter((s) => !overBudget.includes(s)))
    for (const scenario of literalCalls(job.base, grid)) {
      try {
        await applyScenario(job, scenario, report)
        if (findings.some((f) => f.symbol === scenario.symbol && f.tier === 'tested'))
          unresolved.delete(scenario.symbol)
      } catch {
        /* Preserve the gap or try an independently generated typed call. */
      }
    }
    for (const scenario of testCases(job.base, unresolved)) {
      try {
        await applyScenario(job, scenario, report)
        if (findings.some((f) => f.symbol === scenario.symbol && f.tier === 'tested'))
          unresolved.delete(scenario.symbol)
      } catch {
        /* No partial assertion or missing setup counts as evidence. */
      }
    }
    for (const symbol of overBudget) unresolved.delete(symbol)
    for (const symbol of unresolved)
      if (before.get(symbol)?.dynamicStep || after.get(symbol)?.dynamicStep) unresolved.delete(symbol)
    const left = proposals(job.base, unresolved),
      right = proposals(job.head, unresolved)
    for (const [symbol, recipe] of [...right].slice(0, 12)) {
      if (JSON.stringify(left.get(symbol)) !== JSON.stringify(recipe)) continue
      try {
        await applyScenario(job, recipe, report)
      } catch (e) {
        const f = findings.find((x) => x.symbol === symbol)!
        if (f.tier === 'unchecked')
          f.reason = 'Generated call unavailable. ' + (e as Error).message.slice(0, 175)
      }
    }
  }
  return report
}
export const typescript: Adapter = { language: 'typescript', scan, execute: replayModule }
