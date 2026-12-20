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
export function slotKind(type: ts.Type): 'card' | 'printed' | 'display' | 'opaque' | 'catalog' | undefined {
  if (!type.isIntersection()) return
  for (const p of type.getProperties()) {
    const d = p.valueDeclaration
    if (!d || !ts.isPropertySignature(d) || !ts.isComputedPropertyName(d.name)) continue
    const value = d.name.expression.getText()
    if (path(d).endsWith('ui/i18n/slots.ts')) {
      if (value === 'displayValue') return 'display'
      if (value === 'cardValue') return 'card'
      if (value === 'printedValue') return 'printed'
    }
    if (path(d).endsWith('engine/messageFormat.ts')) {
      if (value === 'opaqueValue') return 'opaque'
      if (value === 'catalogValue') return 'catalog'
    }
  }
}

const variants = (type: ts.Type) => type.isUnion() ? type.types : [type]
const unqualified = (type: ts.Type) => variants(type).some(t => slotKind(t) === 'printed')
function printedTitle(symbol: ts.Symbol | undefined) {
  return symbol?.name === 'title' && symbol.declarations?.some(d =>
    /(^|\/)catalog\.ts$/.test(path(d)) ||
    ts.isTypeAliasDeclaration(d.parent.parent) && d.parent.parent.name.text === 'Face')
}

// Follow the returned value, ignoring conditions and unused nested helpers.
function returnedName(fn: ts.Node | undefined, inspect: (n: ts.Expression) => string | undefined) {
  if (!fn || !(ts.isFunctionDeclaration(fn) || ts.isArrowFunction(fn) || ts.isFunctionExpression(fn) ||
    ts.isMethodDeclaration(fn)) || !fn.body) return
  function visit(node: ts.Node): string | undefined {
    // English-only receipts can use the original engine spelling.
    if (ts.isIfStatement(node) && ts.isBinaryExpression(node.expression)) {
      const { left, right, operatorToken } = node.expression
      if (operatorToken.kind === ts.SyntaxKind.EqualsEqualsEqualsToken && left.getText() === 'language.locale' &&
          ts.isStringLiteral(right) && right.text === 'en') return node.elseStatement && visit(node.elseStatement)
    }
    if (ts.isReturnStatement(node) && node.expression) return inspect(node.expression)
    if (!ts.isFunctionLike(node)) return ts.forEachChild(node, visit)
  }
  return ts.isBlock(fn.body) ? visit(fn.body) : inspect(fn.body)
}

// Detect a printed name even when someone first assigns it to an untyped
// string or destructures a Card. This never inspects actual player data.
export function rawCardName(n: ts.Expression, checker: ts.TypeChecker, seen = new Set<ts.Node>()): string | undefined {
  if (seen.has(n)) return
  seen.add(n)
  const raw = (v: ts.Expression) => rawCardName(v, checker, seen)
  if (ts.isAsExpression(n) || ts.isSatisfiesExpression(n) || ts.isNonNullExpression(n) ||
      ts.isParenthesizedExpression(n) || ts.isSpreadElement(n))
    return raw(n.expression)
  if (ts.isConditionalExpression(n)) return raw(n.whenTrue) ?? raw(n.whenFalse)
  if (ts.isBinaryExpression(n)) {
    const op = n.operatorToken.kind
    if (op === ts.SyntaxKind.AmpersandAmpersandToken) return raw(n.right)
    if ([ts.SyntaxKind.PlusToken, ts.SyntaxKind.BarBarToken, ts.SyntaxKind.QuestionQuestionToken].includes(op))
      return raw(n.left) ?? raw(n.right)
    return
  }
  if (ts.isTemplateExpression(n)) {
    for (const s of n.templateSpans) {
      const hit = raw(s.expression) ?? literalCardNames(s.literal.text)[0]
      if (hit) return hit
    }
    return literalCardNames(n.head.text)[0]
  }
  const type = checker.getTypeAtLocation(n)
  if (unqualified(type)) return n.getText()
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
    if (['map', 'flatMap'].includes(callee(n) ?? '') && n.arguments[0]) {
      for (const fn of checker.getTypeAtLocation(n.arguments[0]).getCallSignatures()) {
        const hit = returnedName(fn.declaration, raw)
        if (hit) return hit
      }
    }
    const d = checker.getResolvedSignature(n)?.declaration
    if (d && path(d).endsWith('ui/cards/names.ts')) {
      const source = ts.isArrowFunction(d) ? d.parent : d
      if ((ts.isVariableDeclaration(source) || ts.isFunctionDeclaration(source)) &&
          ['title', 'titleOverride'].includes(source.name?.getText() ?? '')) return n.getText()
      // The second argument identifies the parent corporation. Only the
      // first supplies text for the compact label.
      if (ts.isFunctionDeclaration(source) && source.name?.text === 'identityName' && n.arguments[0])
        return raw(n.arguments[0])
    }
    for (const argument of n.arguments) {
      const hit = raw(argument)
      if (hit) return hit
    }
    // A UI helper can accept an entire card and erase the provenance of
    // its title by returning string. Follow these calls across modules.
    if (d && /(^|\/)ui\//.test(path(d)) &&
        // The resolver must read the original spelling to resolve it.
        !(d.getSourceFile() === n.getSourceFile() && path(d).endsWith('ui/i18n/cards.ts')) &&
        checker.isTypeAssignableTo(checker.getNonNullableType(type), checker.getStringType())) {
      const hit = returnedName(d, raw)
      if (hit) return hit
    }
    if (ts.isPropertyAccessExpression(n.expression)) return raw(n.expression.expression)
  }
}

// Inspect the text actually shown, not JSX conditions, callbacks or
// non-label props used for searching, comparing or inspecting a printing.
function renderedCardName(n: ts.Expression, checker: ts.TypeChecker): string | undefined {
  const shown = (node: ts.Expression) => renderedCardName(node, checker)
  if (ts.isParenthesizedExpression(n) || ts.isAsExpression(n) || ts.isSatisfiesExpression(n))
    return shown(n.expression)
  if (ts.isConditionalExpression(n)) return shown(n.whenTrue) ?? shown(n.whenFalse)
  if (ts.isBinaryExpression(n)) {
    const op = n.operatorToken.kind
    if (op === ts.SyntaxKind.AmpersandAmpersandToken) return shown(n.right)
    if ([ts.SyntaxKind.PlusToken, ts.SyntaxKind.BarBarToken, ts.SyntaxKind.QuestionQuestionToken].includes(op))
      return shown(n.left) ?? shown(n.right)
    return
  }
  // Inspect what a list renders, not the spellings used to filter or sort it.
  if (ts.isCallExpression(n) && ['map', 'flatMap'].includes(callee(n) ?? '')) {
    const fn = n.arguments[0]
    if (fn && (ts.isArrowFunction(fn) || ts.isFunctionExpression(fn))) return returnedName(fn, shown)
    return rawCardName(n, checker)
  }
  const type = checker.getNonNullableType(checker.getTypeAtLocation(n))
  if (checker.isTypeAssignableTo(type, checker.getStringType()) || ts.isArrayLiteralExpression(n) ||
      ts.isCallExpression(n) && ['richText', 'highlight'].includes(callee(n) ?? ''))
    return rawCardName(n, checker)
}

const labels = new Set([
  'title', 'alt', 'placeholder', 'aria-label', 'aria-description', 'aria-valuetext', 'aria-roledescription',
  'label', 'reason', 'help', 'name', 'text', 'caption', 'summary', 'description', 'detail', 'hint',
  'heading', 'subtitle', 'children',
])

// Raw spellings deliberately survive in search and import indexes. Keep
// their use local: once stored in a string field, the brand can be lost.
function spellingIndex(n: ts.Node) {
  const file = path(n)
  if (file.endsWith('ui/i18n/cards.ts') || file.endsWith('ui/i18n/translator.ts')) return true
  const fn = ts.findAncestor(n, ts.isFunctionDeclaration)?.name?.text
  return file.endsWith('ui/workshop/search.ts') && fn === 'indexCard' ||
    file.endsWith('ui/deckText.ts') && fn === 'cardTitles' ||
    file.endsWith('ui/cards/nameMatches.ts') && fn === 'nameMatch'
}

export function checkRenderedTitles(node: ts.Node, checker: ts.TypeChecker, problems: string[]) {
  function issue(where: ts.Node, name?: string) {
    if (!name) return
    const line = where.getSourceFile().getLineAndCharacterOfPosition(where.getStart()).line + 1
    problems.push(relative('.', path(where)) + ':' + line + ' · render a localized card reference for ' + name)
  }
  const key = ts.isPropertyAccessExpression(node) ? node.name :
    ts.isElementAccessExpression(node) ? node.argumentExpression :
      ts.isBindingElement(node) ? node.propertyName ?? node.name : undefined
  if (key && (ts.isIdentifier(key) || ts.isStringLiteralLike(key)) && key.text === 'printedTitle' &&
      /(^|\/)ui\//.test(path(node)) && !spellingIndex(node)) issue(node, node.getText())

  if (ts.isJsxExpression(node) && node.expression) {
    if (ts.isJsxAttribute(node.parent)) {
      if (!labels.has(node.parent.name.getText())) return
    } else {
      const owner = ts.isJsxElement(node.parent) && node.parent.openingElement.tagName.getText()
      if (owner === 'LessonText' || owner === 'Term') return
      // The inspector shows the original English printing as secondary text.
      if (ts.findAncestor(node, a => ts.isJsxElement(a) && a.openingElement.tagName.getText() === 'details' &&
          a.openingElement.attributes.properties.some(p => ts.isJsxAttribute(p) && p.name.getText() === 'lang' &&
            p.initializer && ts.isStringLiteral(p.initializer) && p.initializer.text === 'en'))) return
    }
    issue(node, renderedCardName(node.expression, checker))
  }
  if (ts.isJsxSpreadAttribute(node)) {
    for (const type of variants(checker.getTypeAtLocation(node.expression))) for (const p of type.getProperties()) {
      if (!labels.has(p.name)) continue
      const d = p.valueDeclaration
      if (d && ts.isPropertyAssignment(d)) issue(node, renderedCardName(d.initializer, checker))
      else if (d && ts.isShorthandPropertyAssignment(d)) issue(node, renderedCardName(d.name, checker))
      else if (unqualified(checker.getTypeOfSymbolAtLocation(p, node))) issue(node, p.name)
    }
  }
  // Log parts assembled in the UI can be widened to the wire type. Check
  // explicitly supplied labels at the point where the reference is attached.
  if (ts.isObjectLiteralExpression(node) && /(^|\/)ui\//.test(path(node)) &&
      node.properties.some(p => ts.isPropertyAssignment(p) && p.name.getText() === 'kind' &&
        ts.isStringLiteralLike(p.initializer) && p.initializer.text === 'card')) {
    for (const p of node.properties) {
      if (p.name?.getText() !== 'text') continue
      const value = ts.isPropertyAssignment(p) ? p.initializer : ts.isShorthandPropertyAssignment(p) ? p.name : undefined
      if (value && slotKind(checker.getTypeAtLocation(value)) !== 'card') issue(p, value.getText())
    }
  }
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
      } else if (kind === 'catalog' || kind === 'printed' || !kind && (checker.isTypeAssignableTo(value, checker.getStringType()) ||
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
