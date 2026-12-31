import { conventions } from './percent.ts'
import { literalChoices } from './choices.ts'
import type { Snapshot } from './contract.ts'
import ts from 'typescript'
import type { Behavior } from '../catalog.ts'
import { inputFor, type TrialInput, type Controls } from '../trials.ts'
import { equal, type Atom } from '../types.ts'
import type { Executable } from './contract.ts'

// A form only supplies scalars to a known entry point. No test code,
// imported environment, dates, generated doubles or altered binding.
type Signature = Pick<
  Executable,
  'parameters' | 'isolated' | 'probe' | 'defaultExport' | 'dates' | 'bigints'
>
function controls(
  params: readonly ts.ParameterDeclaration[],
  runner: Signature,
  item: Behavior,
  snapshot: Snapshot,
) {
  if (
    item.unit !== 'plain' ||
    item.fixture ||
    runner.isolated ||
    runner.probe ||
    runner.defaultExport ||
    runner.dates?.length ||
    runner.bigints?.length ||
    !params.length ||
    params.length > 6 ||
    params.length !== runner.parameters.length
  )
    return
  const fields: Controls = {}
  for (const [i, p] of params.entries()) {
    if (
      !ts.isIdentifier(p.name) ||
      p.name.text !== runner.parameters[i] ||
      p.dotDotDotToken ||
      p.questionToken ||
      !p.type
    )
      return
    const key = p.name.text
    if (
      !/^[A-Za-z_][a-zA-Z_0-9]{0,47}$/.test(key) ||
      ['prototype', 'constructor', '__proto__'].includes(key)
    )
      return
    if (p.type.kind === ts.SyntaxKind.NumberKeyword) fields[key] = 'number'
    else if (p.type.kind === ts.SyntaxKind.BooleanKeyword) fields[key] = [true, false]
    else if (ts.isUnionTypeNode(p.type) && p.type.types.length <= 12) {
      const choices: string[] = []
      for (const t of p.type.types) {
        if (
          !ts.isLiteralTypeNode(t) ||
          !ts.isStringLiteral(t.literal) ||
          !t.literal.text ||
          t.literal.text.length > 40
        )
          return
        choices.push(t.literal.text)
      }
      fields[key] = choices
    } else if (ts.isTypeReferenceNode(p.type)) {
      const names = literalChoices(p.type, snapshot)
      if (!names.length) return
      fields[key] = names
    } else return
  }
  if (Object.values(fields).includes('number')) return fields
}

export function attachTrials(
  snapshot: Snapshot,
  item: Behavior,
  params: readonly ts.ParameterDeclaration[],
  runner: Signature,
  requests: TrialInput[],
  run: (rows: Atom[][]) => Atom[],
) {
  const form = controls(params, runner, item, snapshot)
  if (!form) return
  item.editable = form
  const fn = params[0].parent
  if (ts.isFunctionLike(fn) && 'body' in fn && fn.body)
    Object.assign(item, conventions(fn.body, Object.keys(form)))
  replayRequests(item, runner, requests, run)
}
export function replayRequests(
  item: Behavior,
  runner: Signature,
  requests: TrialInput[],
  run: (rows: Atom[][]) => Atom[],
) {
  const wanted = requests.filter((r) => r.name === item.name)
  if (!wanted.length) return
  // Replay separately from the generated grid. Require the same result
  // alone and on both sides of a known successful control in fresh guests.
  const control = item.examples.find((r) => !(typeof r.value === 'object' && 'threw' in r.value))
  if (!control) return
  for (const point of wanted) {
    try {
      const input = inputFor(item, point.input)
      const args = runner.parameters.map((k) => input[k])
      const [value] = run([args])
      if (typeof value === 'object' && 'threw' in value) continue
      const [actual, prior] = run([args, runner.parameters.map((k) => control.input[k])])
      if (!equal(actual, value) || !equal(prior, control.value)) continue
      const known = item.examples.find((r) =>
        runner.parameters.every((k) => equal(r.input[k], input[k])),
      )
      if (known && !equal(known.value, value)) continue
      item.additional ??= []
      item.additional.push({ input, value })
    } catch {
      // Keep the automatic map intact. Missing points stay unchecked.
    }
  }
}
