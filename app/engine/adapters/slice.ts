import ts from 'typescript'
// Fallback for libraries with unrelated UI imports. Retain the original
// declaration texts and transitive local references. Never invent an import
// or replace collaborator behavior with stubs. Initialization is outside scope.
export function declarationSlice(path: string, source: string, symbol: string, fixtures: string[] = []) {
  const file = ts.createSourceFile(path, source, ts.ScriptTarget.ES2022, true)
  const defs = new Map<string, ts.Statement>()
  const imports = new Set<string>()
  for (const s of file.statements) {
    if (ts.isFunctionDeclaration(s) && s.name) defs.set(s.name.text, s)
    else if (ts.isVariableStatement(s) && s.declarationList.flags & ts.NodeFlags.Const) {
      for (const d of s.declarationList.declarations)
        if (ts.isIdentifier(d.name)) defs.set(d.name.text, s)
    } else if (ts.isImportDeclaration(s) && s.importClause) {
      function retain(n: ts.Node) {
        if (ts.isIdentifier(n)) imports.add(n.text)
        ts.forEachChild(n, retain)
      }
      retain(s.importClause)
    }
  }
  const keep = new Set<ts.Statement>()
  function include(name: string) {
    const node = defs.get(name)
    if (!node || keep.has(node)) return
    keep.add(node)
    function visit(n: ts.Node) {
      if (ts.isTypeNode(n)) return
      if (ts.isIdentifier(n)) {
        if (ts.isPropertyAccessExpression(n.parent) && n.parent.name === n) return
        if (imports.has(n.text) && !fixtures.includes(n.text))
          throw Error('Needs imported value ' + n.text)
        include(n.text)
      }
      ts.forEachChild(n, visit)
    }
    visit(node)
  }
  include(symbol)
  if (!keep.size) throw Error('Declaration unavailable.')
  return file.statements
    .filter((n) => keep.has(n))
    .map((n) => n.getText())
    .join('\n')
}
