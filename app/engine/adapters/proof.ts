// The Rust verifier only receives a typed model, never user source code.
// Unknown syntax falls back to examples. This translation covers total,
// side-effect-free Boolean and nonnegative safe-integer selection only.
import ts from 'typescript'
import { execFile } from 'node:child_process'
import { promisify } from 'node:util'
import { mkdtemp, writeFile, rm, access } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import type { Result } from '../types.ts'
import { parse } from '../runtime.ts'
type Term = { kind: 'u64' | 'bool'; value: unknown }
function unsupported(): never {
  throw Error('Outside formal subset')
}
const bool = (value: unknown): Term => ({ kind: 'bool', value })
function lower(source: string, names: Map<string, Term>): Term {
  const file = ts.createSourceFile('op.ts', source, ts.ScriptTarget.ES2022, true)
  const item = file.statements[0]
  const arrow = ts.isVariableStatement(item)
    ? item.declarationList.declarations[0].initializer
    : undefined
  const fn = ts.isFunctionDeclaration(item)
    ? item
    : arrow && ts.isArrowFunction(arrow)
      ? arrow
      : undefined
  if (!fn?.body || fn.parameters.some((p) => p.initializer)) return unsupported()
  let selections = 0
  function expression(e: ts.Expression): Term {
    if (ts.isParenthesizedExpression(e)) return expression(e.expression)
    if (ts.isIdentifier(e)) return names.get(e.text) ?? unsupported()
    if (e.kind === ts.SyntaxKind.TrueKeyword || e.kind === ts.SyntaxKind.FalseKeyword)
      return bool({ bool: e.kind === ts.SyntaxKind.TrueKeyword })
    if (ts.isNumericLiteral(e) && Number.isSafeInteger(Number(e.text)))
      return { kind: 'u64', value: { u64: Number(e.text) } }
    if (ts.isConditionalExpression(e))
      return choose(expression(e.condition), expression(e.whenTrue), expression(e.whenFalse))
    if (ts.isPrefixUnaryExpression(e) && e.operator === ts.SyntaxKind.ExclamationToken) {
      const x = expression(e.operand)
      return x.kind === 'bool' ? bool({ not: x.value }) : unsupported()
    }
    if (
      ts.isCallExpression(e) &&
      e.arguments.length === 2 &&
      ['Math.min', 'Math.max'].includes(e.expression.getText())
    ) {
      if (++selections > 6) return unsupported()
      const a = expression(e.arguments[0]),
        b = expression(e.arguments[1])
      if (a.kind !== 'u64' || b.kind !== 'u64') return unsupported()
      // On nonnegative safe integers there is no NaN or signed zero.
      // Selection is exact. Keep nested expressions bounded before expanding.
      const lo = e.expression.getText() === 'Math.min'
      return choose(bool({ le: [a.value, b.value] }), lo ? a : b, lo ? b : a)
    }
    if (!ts.isBinaryExpression(e)) return unsupported()
    const a = expression(e.left),
      b = expression(e.right)
    if (a.kind !== b.kind) return unsupported()
    const op = e.operatorToken.getText(),
      pair = [a.value, b.value]
    if (op === '===') return bool({ eq: pair })
    if (op === '!==') return bool({ not: { eq: pair } })
    if (a.kind === 'bool') {
      if (op === '&&') return bool({ and: pair })
      if (op === '||') return bool({ or: pair })
      return unsupported()
    }
    if (op === '<' || op === '>') return bool({ lt: op === '>' ? pair.reverse() : pair })
    if (op === '<=' || op === '>=') return bool({ le: op === '>=' ? pair.reverse() : pair })
    return unsupported()
  }
  function choose(test: Term, left: Term, right: Term): Term {
    if (test.kind !== 'bool' || left.kind !== right.kind) return unsupported()
    return { kind: left.kind, value: { if: [test.value, left.value, right.value] } }
  }
  function body(nodes: readonly ts.Statement[]): Term {
    const [first, ...rest] = nodes
    if (!first) return unsupported()
    if (ts.isBlock(first) && !rest.length) return body(first.statements)
    if (ts.isReturnStatement(first) && !rest.length && first.expression)
      return expression(first.expression)
    if (ts.isIfStatement(first) && (!first.elseStatement || !rest.length)) {
      return choose(
        expression(first.expression),
        body([first.thenStatement]),
        body(first.elseStatement ? [first.elseStatement] : rest),
      )
    }
    return unsupported()
  }
  return ts.isBlock(fn.body) ? body(fn.body.statements) : expression(fn.body)
}

const exec = promisify(execFile)
const binary =
  process.env.PARALLAX_BIN || fileURLToPath(new URL('../../../target/release/parallax', import.meta.url))
export async function proveEqual(
  before: string,
  after: string,
  r: Result,
  ceiling?: string,
  lowerBound = false,
  isolated = false,
) {
  if (r.changed || !r.checked) return
  let tmp: string | undefined
  try {
    await access(binary)
    const a = parse(before),
      b = parse(after)
    if (a.name !== b.name || JSON.stringify(a.params) !== JSON.stringify(b.params)) return
    const names = new Map<string, Term>()
    let guard: unknown = { bool: true }
    const inputs = a.params.map((p, i) => {
      const d = r.domains[p.name],
        name = 'x' + i
      if (p.allowed || !d) return unsupported()
      const ref = { ref: name }
      if (p.kind === 'number' && 'min' in d && d.min >= 0 && Number.isSafeInteger(d.max)) {
        names.set(p.name, { kind: 'u64', value: ref })
        guard = { and: [guard, { and: [{ le: [{ u64: d.min }, ref] }, { le: [ref, { u64: d.max }] }] }] }
        return { name, type: 'u64' }
      }
      if (p.kind === 'boolean' && 'values' in d && d.values.includes(true) && d.values.includes(false)) {
        names.set(p.name, bool(ref))
        return { name, type: 'bool' }
      }
      return unsupported()
    })
    const left = lower(before, names),
      right = lower(after, names)
    if (left.kind !== right.kind) return
    const model = {
      version: 1,
      bindings: [
        { name: 'old', value: left.value },
        { name: 'next', value: right.value },
      ],
    }
    if (ceiling && (left.kind !== 'u64' || names.get(ceiling)?.kind !== 'u64')) return
    const spec = {
      version: 1,
      scope: ceiling
        ? 'Return value is at ' +
          (lowerBound ? 'least ' : 'most ') +
          ceiling +
          ' for the selected integers and Booleans.' +
          (isolated
            ? ' Isolated declaration, native Math, all arguments supplied. Excludes initialization.'
            : '')
        : 'Equality inside the displayed nonnegative integer and Boolean domain only.',
      inputs,
      outputs: ['old', 'next'].map((name) => ({ name, type: left.kind })),
      requirements: [
        {
          id: ceiling ? (lowerBound ? 'floor' : 'ceiling') : 'same',
          description: ceiling
            ? (lowerBound ? 'Lower' : 'Upper') + ' bound on the return value'
            : 'Equal return values throughout the selected domain',
          revision: 1,
          required: true,
          approved: false,
          when: guard,
          assert: ceiling
            ? {
                le: lowerBound
                  ? [names.get(ceiling)!.value, { ref: 'next' }]
                  : [{ ref: 'next' }, names.get(ceiling)!.value],
              }
            : { eq: [{ ref: 'old' }, { ref: 'next' }] },
        },
      ],
    }
    tmp = await mkdtemp(join(tmpdir(), 'parallax-'))
    await Promise.all([
      writeFile(join(tmp, 'spec'), JSON.stringify(spec)),
      writeFile(join(tmp, 'model'), JSON.stringify(model)),
    ])
    const settings = {
      cwd: tmp,
      env: { PATH: process.env.PATH },
      timeout: 7000,
      maxBuffer: 1024 * 1024,
      encoding: 'utf8' as const,
    }
    const args = ['--spec', 'spec', '--model', 'model', '--format', 'json', '--timeout-ms', '1500']
    // Deliberately keep the generated obligation unapproved. A proven theorem
    // and permission to change a business rule are independent outcomes.
    const raw = await exec(binary, ['verify', ...args], settings).then(
      (v) => v.stdout,
      (e) => (e.code === 2 ? e.stdout : ''),
    )
    const report = JSON.parse(raw)
    if (report.results.length !== 1 || report.results[0].outcome !== 'proven') return
    await writeFile(join(tmp, 'report'), raw)
    const replay = JSON.parse(
      (await exec(binary, ['replay-evidence', ...args, '--report', 'report'], settings)).stdout,
    )
    if (
      replay.exit_code === 0 &&
      replay.queries_replayed === 2 &&
      replay.solver_agreement === 'passed'
    ) {
      r.proof = {
        solver: report.solver_version,
        scope: spec.scope,
        model: report.model_sha256,
        queries: 2,
      }
    }
  } catch {
    return
  } finally {
    if (tmp) await rm(tmp, { recursive: true, force: true })
  }
}
