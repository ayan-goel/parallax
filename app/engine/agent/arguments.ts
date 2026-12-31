import ts from 'typescript'
import type { Snapshot } from '../adapters/contract.ts'
import { declaration } from '../adapters/choices.ts'
import { record, type Data } from './plan.ts'

// Transpilation erases type annotations. A calculation may ignore an
// omitted required field on one branch and still return a plausible value.
// Check resolvable records without invoking a project compiler or plugin.
export function requireFields(source: Snapshot, node: ts.FunctionLikeDeclaration, args: Data[]) {
  let budget = 256
  function check(t: ts.TypeNode | undefined, value: Data, depth: number) {
    if (!t) return
    if (--budget < 0 || depth > 7) throw Error('The input type is too large to inspect.')
    const decl = declaration(t, source)
    if (decl && ts.isTypeAliasDeclaration(decl) && !decl.typeParameters) {
      check(decl.type, value, depth + 1)
      return
    }
    if (ts.isIntersectionTypeNode(t)) {
      for (const child of t.types) check(child, value, depth + 1)
      return
    }
    if (ts.isArrayTypeNode(t)) {
      if (!Array.isArray(value)) throw Error('Expected an array.')
      for (const x of value) check(t.elementType, x, depth + 1)
      return
    }
    const kind = t.kind
    if (
      (kind === ts.SyntaxKind.NumberKeyword && typeof value !== 'number') ||
      (kind === ts.SyntaxKind.StringKeyword && typeof value !== 'string') ||
      (kind === ts.SyntaxKind.BooleanKeyword && typeof value !== 'boolean')
    )
      throw Error('A proposed input has the wrong scalar type.')
    const type = decl ?? t
    if (!(ts.isTypeLiteralNode(type) || ts.isInterfaceDeclaration(type))) return
    if (!record(value)) throw Error('Expected a record argument.')
    for (const field of type.members) {
      if (
        !ts.isPropertySignature(field) ||
        !(ts.isIdentifier(field.name) || ts.isStringLiteral(field.name))
      )
        continue
      const name = field.name.text
      if (!Object.hasOwn(value, name)) {
        if (!field.questionToken) throw Error('The proposed record omits a required field.')
        continue
      }
      check(field.type, value[name], depth + 1)
    }
  }
  args.forEach((value, i) => check(node.parameters[i]?.type, value, 0))
}
