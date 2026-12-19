import ts from 'typescript'
import { relative } from 'node:path'
import { literalCardNames } from '../ui/i18n/cards.ts'

const path = (node: ts.Node) => node.getSourceFile().fileName.replaceAll('\\', '/')
const callee = (n: ts.CallExpression) =>
  ts.isIdentifier(n.expression) ? n.expression.text : ts.isPropertyAccessExpression(n.expression) ? n.expression.name.text : undefined

export function isInterfaceCall(n: ts.CallExpression, checker: ts.TypeChecker) {
  if (['t', 'tr', 'inline'].includes(callee(n) ?? '')) return true
  // Catch destructuring and renamed local translators. Translate's signature
  // is shared with formatMessage; the formatter itself does no lookup.
  const signature = checker.getResolvedSignature(n)?.declaration
  if (!signature) return false
  if (path(signature).endsWith('ui/i18n/translator.ts')) {
    const declaration = ts.isArrowFunction(signature) ? signature.parent : signature
    return (ts.isVariableDeclaration(declaration) || ts.isFunctionDeclaration(declaration)) &&
      ['t', 'inline'].includes(declaration.name?.getText() ?? '')
  }
  if (!path(signature).endsWith('engine/messageFormat.ts') || !ts.isFunctionDeclaration(signature) ||
      signature.name?.text !== 'formatMessage') return false
  const symbol = checker.getSymbolAtLocation(n.expression)
  return !!symbol && (symbol.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(symbol) : symbol).name !== 'formatMessage'
}

// Identity of the unique symbol survives aliasing and type intersections
// such as Card & { title: LocalizedTitle }. Ordinary strings lack this marker.
export function slotKind(type: ts.Type): 'card' | 'display' | 'opaque' | 'catalog' | undefined {
  if (!type.isIntersection()) return
  for (const p of type.getProperties()) {
    const d = p.valueDeclaration
    if (!d || !ts.isPropertySignature(d) || !ts.isComputedPropertyName(d.name)) continue
    const value = d.name.expression.getText()
    if (path(d).endsWith('ui/i18n/slots.ts')) {
      if (value === 'displayValue') return 'display'
      if (value === 'cardValue') return 'card'
    }
    if (path(d).endsWith('engine/messageFormat.ts')) {
      if (value === 'opaqueValue') return 'opaque'
      if (value === 'catalogValue') return 'catalog'
    }
  }
}

const variants = (type: ts.Type) => type.isUnion() ? type.types : [type]
function printedTitle(symbol: ts.Symbol | undefined) {
  return symbol?.name === 'title' && symbol.declarations?.some(d =>
    /(^|\/)catalog\.ts$/.test(path(d)) ||
    ts.isTypeAliasDeclaration(d.parent.parent) && d.parent.parent.name.text === 'Face')
}

// Detect a printed name even when someone first assigns it to an untyped
// string or destructures a Card. This never inspects actual player data.
export function rawCardName(n: ts.Expression, checker: ts.TypeChecker, seen = new Set<ts.Node>()): string | undefined {
  if (seen.has(n)) return
  seen.add(n)
  const raw = (v: ts.Expression) => rawCardName(v, checker, seen)
  if (ts.isAsExpression(n) || ts.isSatisfiesExpression(n) || ts.isNonNullExpression(n) || ts.isParenthesizedExpression(n))
    return raw(n.expression)
  if (ts.isConditionalExpression(n)) return raw(n.whenTrue) ?? raw(n.whenFalse)
  if (ts.isBinaryExpression(n)) return raw(n.left) ?? raw(n.right)
  if (ts.isTemplateExpression(n)) {
    for (const s of n.templateSpans) {
      const hit = raw(s.expression) ?? literalCardNames(s.literal.text)[0]
      if (hit) return hit
    }
    return literalCardNames(n.head.text)[0]
  }
  const type = checker.getTypeAtLocation(n)
  if (slotKind(checker.getNonNullableType(type))) return
  for (const v of variants(type)) if (v.isStringLiteral()) {
    const hit = literalCardNames(v.value)[0]
    if (hit) return hit
  }
  const symbol = ts.isShorthandPropertyAssignment(n.parent)
    ? checker.getShorthandAssignmentValueSymbol(n.parent) : checker.getSymbolAtLocation(n)
  if (printedTitle(symbol)) return n.getText()
  if (ts.isElementAccessExpression(n) && n.argumentExpression && ts.isStringLiteralLike(n.argumentExpression) &&
      printedTitle(checker.getTypeAtLocation(n.expression).getProperty(n.argumentExpression.text))) return n.getText()
  const declaration = symbol?.valueDeclaration
  if (declaration) {
    if ((ts.isVariableDeclaration(declaration) || ts.isPropertyAssignment(declaration)) && declaration.initializer)
      return raw(declaration.initializer)
    if (ts.isBindingElement(declaration)) {
      const key = (declaration.propertyName ?? declaration.name).getText()
      if (printedTitle(checker.getTypeAtLocation(declaration.parent).getProperty(key))) return key
    }
  }
  if (ts.isArrayLiteralExpression(n)) {
    for (const item of n.elements) {
      const hit = raw(item)
      if (hit) return hit
    }
  }
  if (ts.isArrowFunction(n) && !ts.isBlock(n.body)) return raw(n.body)
  if (ts.isCallExpression(n)) {
    if (isInterfaceCall(n, checker)) return
    const d = checker.getResolvedSignature(n)?.declaration
    if (d && path(d).endsWith('ui/cards/names.ts')) {
      const source = ts.isArrowFunction(d) ? d.parent : d
      if ((ts.isVariableDeclaration(source) || ts.isFunctionDeclaration(source)) &&
          ['title', 'titleOverride'].includes(source.name?.getText() ?? '')) return n.getText()
    }
    for (const argument of n.arguments) {
      const hit = raw(argument)
      if (hit) return hit
    }
    if (ts.isPropertyAccessExpression(n.expression)) return raw(n.expression.expression)
  }
}

// Inspect the text actually shown, not JSX conditions, callbacks or
// non-label props used for searching, comparing or inspecting a printing.
export function renderedCardName(n: ts.Expression, checker: ts.TypeChecker): string | undefined {
  const shown = (node: ts.Expression) => renderedCardName(node, checker)
  if (ts.isParenthesizedExpression(n)) return shown(n.expression)
  if (ts.isConditionalExpression(n)) return shown(n.whenTrue) ?? shown(n.whenFalse)
  if (ts.isBinaryExpression(n)) {
    const op = n.operatorToken.kind
    if (op === ts.SyntaxKind.AmpersandAmpersandToken) return shown(n.right)
    if ([ts.SyntaxKind.PlusToken, ts.SyntaxKind.BarBarToken, ts.SyntaxKind.QuestionQuestionToken].includes(op))
      return shown(n.left) ?? shown(n.right)
    return
  }
  const type = checker.getNonNullableType(checker.getTypeAtLocation(n))
  if (checker.isTypeAssignableTo(type, checker.getStringType())) return rawCardName(n, checker)
}

export function checkInterface(n: ts.CallExpression, checker: ts.TypeChecker, problems: string[], recognized = isInterfaceCall(n, checker)) {
  const issue = (v: ts.Node, message: string) => {
    const line = v.getSourceFile().getLineAndCharacterOfPosition(v.getStart()).line + 1
    problems.push(relative('.', path(v)).replaceAll('\\', '/') + ':' + line + ' · ' + message)
  }
  const [key, args] = n.arguments
  if (!key) return
  if (!recognized) {
    const d = checker.getResolvedSignature(n)?.declaration
    if (d && ts.isFunctionDeclaration(d) &&
        (path(d).endsWith('ui/i18n/slots.ts') && d.name?.text === 'display' ||
         path(d).endsWith('engine/messageFormat.ts') && (d.name?.text === 'opaque' || d.name?.text === 'catalogKey'))) {
      const raw = rawCardName(key, checker)
      if (raw) issue(key, 'Resolve the public card before wrapping ' + raw)
      if (d.name?.text === 'catalogKey') {
        if (variants(checker.getTypeAtLocation(key)).some(t => slotKind(t) || t.flags & ts.TypeFlags.Any) ||
            ts.isTemplateExpression(key) || ts.isBinaryExpression(key) && key.operatorToken.kind === ts.SyntaxKind.PlusToken)
          issue(key, 'Use a fixed template with slots instead of an assembled catalog key')
      }
    }
    return
  }
  // The resolver gets Heist printings from the interface catalog itself.
  const printing = path(n).endsWith('ui/i18n/cards.ts') && key.getText() === 'c.title'
  if (!printing && variants(checker.getTypeAtLocation(key)).some(t => !t.isStringLiteral() && slotKind(t) !== 'catalog'))
    issue(key, 'Use a fixed template or an explicit catalogKey for a data-driven lookup')
  if (!args) return
  const resolvesNames = ts.isCallExpression(n.parent) && callee(n.parent) === 'names'
  const check = (type: ts.Type, where: ts.Node, slot: string) => {
    for (const value of variants(type)) {
      const kind = slotKind(value)
      if (resolvesNames && kind === 'opaque') issue(where, 'Do not reinterpret opaque data as a card name')
      if (value.isStringLiteral()) {
        const name = literalCardNames(value.value)[0]
        if (name) issue(where, 'Resolve card name ' + name + ' in slot ' + slot)
      } else if (kind === 'catalog' || !kind && (checker.isTypeAssignableTo(value, checker.getStringType()) ||
          value.flags & (ts.TypeFlags.Any | ts.TypeFlags.Unknown | ts.TypeFlags.TypeParameter))) {
        issue(where, 'Slot ' + slot + ' needs a localized title, formatted display text or opaque data')
      }
    }
  }
  // Inspect the actual argument type, including shorthands, widths inferred
  // through spreads and both indexed and named properties on forwarded maps.
  for (const type of variants(checker.getTypeAtLocation(args))) {
    if (type.flags & (ts.TypeFlags.Any | ts.TypeFlags.Unknown)) issue(args, 'Unknown translation arguments')
    for (const slot of type.getProperties()) {
      const d = slot.valueDeclaration
      if (d && ts.isPropertyAssignment(d) && d.parent === args) {
        // English-only Translate callbacks have no branded return type.
        if (!ts.isCallExpression(d.initializer) || !isInterfaceCall(d.initializer, checker))
          check(checker.getTypeAtLocation(d.initializer), d, slot.name)
      }
      else check(checker.getTypeOfSymbolAtLocation(slot, args), args, slot.name)
    }
    for (const info of checker.getIndexInfosOfType(type)) check(info.type, args, '*')
  }
}
