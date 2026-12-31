import ts from 'typescript'
import type { SourceHint } from '../catalog.ts'

// Navigation only. Preserve names and locations, never source literals,
// storage keys or values. A syntactic reference is not evidence of a call.
export function sourceHints(file: ts.SourceFile) {
  const imports = new Set<string>()
  for (const s of file.statements)
    if (ts.isImportDeclaration(s) && s.importClause && !s.importClause.isTypeOnly) {
      if (s.importClause.name) imports.add(s.importClause.name.text)
      const bindings = s.importClause.namedBindings
      if (bindings && ts.isNamedImports(bindings))
        for (const b of bindings.elements) if (!b.isTypeOnly) imports.add(b.name.text)
      if (bindings && ts.isNamespaceImport(bindings)) imports.add(bindings.name.text)
    }
  const results = new Map<number, SourceHint>()
  const name = (s: string) => /^[A-Za-z_$][a-zA-Z_$0-9]{0,47}$/.test(s)
  function visit(n: ts.Node, outer?: SourceHint) {
    let here = outer
    if (ts.isTypeNode(n)) return
    if (ts.isFunctionLike(n) && 'body' in n && n.body) {
      here = {
        line: file.getLineAndCharacterOfPosition(n.getStart()).line + 1,
        parameters: n.parameters
          .slice(0, 6)
          .flatMap((p) => (ts.isIdentifier(p.name) && name(p.name.text) ? [p.name.text] : [])),
        imports: [],
        storage: false,
        network: false,
        state: false,
      }
      results.set(n.body.getStart(), here)
    }
    if (
      here &&
      ts.isIdentifier(n) &&
      !(ts.isPropertyAccessExpression(n.parent) && n.parent.name === n)
    ) {
      if (
        imports.has(n.text) &&
        name(n.text) &&
        here.imports.length < 5 &&
        !here.imports.includes(n.text)
      )
        here.imports.push(n.text)
      if (n.text === 'localStorage' || n.text === 'sessionStorage') here.storage = true
      if (n.text === 'fetch' && ts.isCallExpression(n.parent) && n.parent.expression === n)
        here.network = true
      // A location parameter called state does not imply mutable app state.
      if (
        !here.parameters.includes(n.text) &&
        ((/^(?:state|store)$/.test(n.text) &&
          ts.isPropertyAccessExpression(n.parent) &&
          n.parent.expression === n) ||
          (/^(?:useState|useStore|createSignal|createStore)$/.test(n.text) &&
            ts.isCallExpression(n.parent) &&
            n.parent.expression === n))
      )
        here.state = true
    }
    ts.forEachChild(n, (c) => visit(c, here))
  }
  visit(file)
  return results
}
