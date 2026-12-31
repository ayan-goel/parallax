import ts from 'typescript'
import type { Controls } from '../trials.ts'
import type { Snapshot } from './contract.ts'
import { recordShape } from './imported.ts'

// Accept a flat object only when its declared fields, initializer keys and
// destructuring agree. Ignore an empty choice used as a form placeholder.
export function objectState(
  snapshot: Snapshot,
  file: ts.SourceFile,
  hook: ts.CallExpression,
  body: ts.ConciseBody,
) {
  const [value] = hook.arguments,
    type = hook.typeArguments?.[0]
  if (!type || !value || !ts.isObjectLiteralExpression(value) || !ts.isBlock(body)) return
  const [decl] = body.statements
  if (!decl || !ts.isVariableStatement(decl) || decl.declarationList.declarations.length !== 1) return
  const data = decl.declarationList.declarations[0]
  if (!data.initializer || !ts.isIdentifier(data.initializer) || !ts.isObjectBindingPattern(data.name))
    return
  const stateName = data.initializer.text
  let fields
  try {
    fields = recordShape(snapshot, file)(type)
  } catch {
    return
  }
  if (
    !fields.length ||
    fields.length > 6 ||
    fields.length !== data.name.elements.length ||
    fields.length !== value.properties.length
  )
    return
  const shape: Controls = {}
  const props: string[] = []
  for (const field of fields) {
    if (!ts.isIdentifier(field.name) || !field.type || !/^[a-zA-Z]\w{0,40}$/.test(field.name.text))
      return
    const name = field.name.text
    if (
      ['constructor', 'prototype'].includes(name) ||
      !data.name.elements.some((e) => e.getText() === name)
    )
      return
    const prop = value.properties.find((p) => p.name?.getText() === name)
    if (!prop || !ts.isPropertyAssignment(prop)) return
    const initial = prop.initializer
    const i = props.length
    const types = ts.isUnionTypeNode(field.type) ? field.type.types : [field.type]
    if (
      types.every(
        (t) => t.kind === ts.SyntaxKind.StringKeyword || t.kind === ts.SyntaxKind.NumberKeyword,
      ) &&
      (ts.isNumericLiteral(initial) || ts.isStringLiteral(initial))
    ) {
      shape[name] = 'number'
      props.push(name + ':' + (ts.isStringLiteral(initial) ? 'String(__px' + i + ')' : '__px' + i))
    } else {
      const choices = types.map((t) =>
        ts.isLiteralTypeNode(t) && ts.isStringLiteral(t.literal) ? t.literal.text : undefined,
      )
      if (choices.some((k) => k === undefined || k.length > 40)) return
      const options = choices.filter((v): v is string => !!v)
      if (!options.length || options.length > 8) return
      shape[name] = options
      props.push(name + ':__px' + i)
    }
  }
  return { shape, stateName, init: 'const ' + stateName + '={' + props.join(',') + '};' }
}
