import ts from 'typescript'
import { candidates } from './module.ts'
import type { Snapshot } from './contract.ts'
const clean = (s: string) => /^[a-zA-Z][\w -]{0,39}$/.test(s)

// A pinned, unambiguous declaration is the only source of a finite choice list.
export function declaration(t: ts.TypeNode, source: Snapshot) {
  if (!ts.isTypeReferenceNode(t) || t.typeArguments || !ts.isIdentifier(t.typeName)) return
  let file = t.getSourceFile(),
    name = t.typeName.text
  for (const n of file.statements) {
    if (!ts.isImportDeclaration(n) || !ts.isStringLiteral(n.moduleSpecifier)) continue
    const names = n.importClause?.namedBindings
    if (!names || !ts.isNamedImports(names)) continue
    const target = names.elements.find((x) => x.name.text === name)
    if (!target) continue
    const bound = source.bindings?.[n.moduleSpecifier.text]
    const paths = (bound ? [bound] : candidates(n.moduleSpecifier.text, file.fileName)).filter((p) =>
      Object.hasOwn(source.files, p),
    )
    if (paths.length !== 1) return
    name = target.propertyName?.text ?? name
    file = ts.createSourceFile(paths[0], source.files[paths[0]], ts.ScriptTarget.ES2022, true)
    break
  }
  const defs = file.statements.filter(
    (x): x is ts.EnumDeclaration | ts.InterfaceDeclaration | ts.TypeAliasDeclaration =>
      (ts.isEnumDeclaration(x) || ts.isInterfaceDeclaration(x) || ts.isTypeAliasDeclaration(x)) &&
      x.name.text === name,
  )
  if (defs.length === 1) return defs[0]
}
export function literalChoices(t: ts.TypeNode, snapshot: Snapshot): string[] {
  const target = declaration(t, snapshot)
  const literal = target && ts.isTypeAliasDeclaration(target) ? target.type : t
  const names =
    target && ts.isEnumDeclaration(target)
      ? target.members.map((m) =>
          m.initializer && ts.isStringLiteral(m.initializer) ? m.initializer.text : '',
        )
      : ts.isUnionTypeNode(literal)
        ? literal.types.map((v) =>
            ts.isLiteralTypeNode(v) && ts.isStringLiteral(v.literal) ? v.literal.text : '',
          )
        : []
  if (
    !names.length ||
    names.length > 64 ||
    !names.every(clean) ||
    new Set(names.map((n) => n.toLowerCase())).size !== names.length
  )
    return []
  return names
}
