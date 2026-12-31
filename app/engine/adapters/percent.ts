import ts from 'typescript'

// Recognize only direct rate conversions in the observed function. Refuse
// the month inference without a monthly rate used in the compound factor.
export function conventions(body: ts.Node, keys: string[]) {
  const aliases = new Map(keys.map((k) => [k, k]))
  const percents = new Set<string>(),
    years = new Set<string>(),
    months = new Set<string>()
  const inHundredths = new Map<string, string>(),
    monthlyRate = new Set<string>()
  function scalar(e: ts.Expression): string | undefined {
    if (ts.isParenthesizedExpression(e)) return scalar(e.expression)
    if (ts.isIdentifier(e)) return aliases.get(e.text)
    if (
      ts.isCallExpression(e) &&
      e.arguments.length === 1 &&
      ['parseInt', 'parseFloat', 'Number'].includes(e.expression.getText())
    )
      return scalar(e.arguments[0])
  }
  const rateKey = (key: string | undefined) => !!key && /(?:rate|interest)$/i.test(key)
  function division(e: ts.Expression) {
    if (!ts.isBinaryExpression(e) || e.operatorToken.kind !== ts.SyntaxKind.SlashToken) return
    const lhs = e.left,
      rhs = e.right.getText().replace(/\s/g, '')
    const key = scalar(lhs)
    if (key && rateKey(key)) {
      if (['1200', '(12*100)', '(100*12)'].includes(rhs)) return key
      if (rhs === '100' && /annual|yearly/i.test(key)) percents.add(key)
    }
    if (
      ts.isBinaryExpression(lhs) &&
      lhs.operatorToken.getText() === '/' &&
      ['12/100', '100/12'].includes(lhs.right.getText() + '/' + rhs)
    ) {
      const k = scalar(lhs.left)
      if (rateKey(k)) return k
    }
    if (ts.isIdentifier(lhs) && rhs === '12') return inHundredths.get(lhs.text)
  }
  function visit(n: ts.Node) {
    if (ts.isFunctionLike(n)) return
    if (ts.isVariableDeclaration(n) && n.initializer && ts.isIdentifier(n.name)) {
      const expr = n.initializer,
        name = n.name.text,
        k = scalar(expr)
      if (k) aliases.set(name, k)
      if (
        ts.isBinaryExpression(expr) &&
        expr.operatorToken.getText() === '/' &&
        expr.right.getText() === '100'
      ) {
        const raw = scalar(expr.left)
        if (raw && rateKey(raw)) inHundredths.set(name, raw)
      }
      const monthly = division(expr)
      if (monthly) monthlyRate.add(name)
    }
    if (ts.isBinaryExpression(n)) {
      const current = scalar(n.left)
      if (
        current &&
        n.operatorToken.getText() === '*' &&
        n.right.getText() === '12' &&
        /duration|term|tenure/i.test(current) &&
        !/months/i.test(current)
      )
        years.add(current)
      const pct = division(n)
      if (pct) percents.add(pct)
    }
    if (ts.isCallExpression(n) && n.expression.getText() === 'Math.pow' && n.arguments.length === 2) {
      const [base, exponent] = n.arguments
      const term = scalar(exponent)
      if (
        term &&
        /duration|term|tenure/i.test(term) &&
        ts.isBinaryExpression(base) &&
        base.left.getText() === '1' &&
        base.operatorToken.getText() === '+' &&
        monthlyRate.has(base.right.getText())
      )
        months.add(term)
    }
    ts.forEachChild(n, visit)
  }
  visit(body)
  for (const key of years)
    if (months.has(key)) {
      months.delete(key)
      years.delete(key)
    }
  return { percentages: [...percents], years: [...years], months: [...months] }
}
