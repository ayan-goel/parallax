import ts from 'typescript'
import type { Snapshot } from './contract.ts'
import { candidates } from './module.ts'

// Read declarations from the same bounded source snapshot as the runtime.
// No package metadata, disk search, compiler plugin or test code participates.
export function recordShape(snapshot: Snapshot, entry: ts.SourceFile) {
  const docs = new Map([[snapshot.path, entry]])
  type Declaration = ts.TypeAliasDeclaration | ts.InterfaceDeclaration
  type Bound = { node: ts.TypeNode; path: string }
  function reject(): never {
    throw Error('Unknown or ambiguous record')
  }
  function resolve(path: string, key: string, exported = false): Declaration {
    const file = docs.get(path)
    if (!file) reject()
    const locals = file.statements.filter(
      (n): n is Declaration =>
        (ts.isInterfaceDeclaration(n) || ts.isTypeAliasDeclaration(n)) && n.name.text === key,
    )
    if (
      locals.length === 1 &&
      (!exported || locals[0].modifiers?.some((m) => m.kind === ts.SyntaxKind.ExportKeyword))
    )
      return locals[0]
    if (locals.length || exported) reject()
    const matches = []
    for (const n of file.statements) {
      if (!ts.isImportDeclaration(n) || !ts.isStringLiteral(n.moduleSpecifier)) continue
      const list = n.importClause?.namedBindings
      if (!list || !ts.isNamedImports(list)) continue
      for (const i of list.elements)
        if (i.name.text === key) {
          const hits = candidates(n.moduleSpecifier.text, path).filter((p) =>
            Object.hasOwn(snapshot.files, p),
          )
          if (hits.length !== 1) reject()
          matches.push({ path: hits[0], key: (i.propertyName ?? i.name).text })
        }
    }
    if (matches.length !== 1) reject()
    const dep = matches[0]
    if (!docs.has(dep.path)) {
      if (docs.size >= 12) reject()
      const f = ts.createSourceFile(dep.path, snapshot.files[dep.path], ts.ScriptTarget.ES2022, true)
      if ((f as unknown as { parseDiagnostics: unknown[] }).parseDiagnostics.length) reject()
      docs.set(dep.path, f)
    }
    return resolve(dep.path, dep.key, true)
  }
  return (type: ts.TypeNode) => {
    const fields: ts.PropertySignature[] = []
    function walk(
      path: string,
      n: ts.TypeNode | ts.InterfaceDeclaration,
      depth: number,
      params: Map<string, Bound>,
    ) {
      if (depth > 7 || fields.length > 6) reject()
      if (ts.isTypeReferenceNode(n) && ts.isIdentifier(n.typeName)) {
        const name = n.typeName.text,
          param = params.get(name)
        if (param) return walk(param.path, param.node, depth + 1, new Map())
        const decl = resolve(path, name)
        if ((decl.typeParameters?.length ?? 0) !== (n.typeArguments?.length ?? 0)) reject()
        const args = new Map(
          (decl.typeParameters ?? []).map((p, i) => [p.name.text, { node: n.typeArguments![i], path }]),
        )
        return walk(
          decl.getSourceFile().fileName,
          ts.isInterfaceDeclaration(decl) ? decl : decl.type,
          depth + 1,
          args,
        )
      }
      if (ts.isParenthesizedTypeNode(n)) return walk(path, n.type, depth + 1, params)
      if (ts.isIntersectionTypeNode(n)) {
        if (n.types.length > 4) reject()
        for (const part of n.types) walk(path, part, depth + 1, params)
        return
      }
      if (!(ts.isTypeLiteralNode(n) || (ts.isInterfaceDeclaration(n) && !n.heritageClauses))) reject()
      for (const p of n.members) {
        if (
          !ts.isPropertySignature(p) ||
          !ts.isIdentifier(p.name) ||
          fields.some((f) => f.name.getText() === p.name.getText())
        )
          reject()
        if (!p.questionToken) fields.push(p)
      }
    }
    walk(snapshot.path, type, 0, new Map())
    return fields
  }
}
