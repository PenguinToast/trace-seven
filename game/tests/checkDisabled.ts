import { relative } from 'node:path'
import ts from 'typescript'
import { isInterfaceCall } from './checkInterface.ts'

// A boolean only says *when*. Require an explicit choice even for
// expressions, wrapper components, optional attributes and spread props.
// NativeDisabled carries that choice through the type checker, not the DOM.
export function checkDisabled(program: ts.Program, problems: string[]) {
  const checker = program.getTypeChecker()
  const helpers = program.getSourceFile('ui/disabled.ts')
  const contract = helpers?.statements
    .find(node => ts.isTypeAliasDeclaration(node) && node.name.text === 'NativeDisabled')
  if (!contract) throw Error('Missing NativeDisabled contract')
  const disabled = checker.getTypeAtLocation(contract)
  const variants = (type: ts.Type) => type.isUnion() ? type.types : [type]
  const keys = ['disabled', 'aria-disabled']
  const generic = /^(?:disabled|blocked|unavailable(?: now)?|not available|cannot use)[.!…]?$/i
  function empty(value: string) { return !value.trim() || generic.test(value.trim()) }
  function unexplained(node: ts.Node, translated = false): boolean {
    if (ts.isJsxExpression(node)) return !node.expression || unexplained(node.expression)
    if (ts.isJsxFragment(node)) return node.children.every(child => unexplained(child))
    if (ts.isJsxElement(node) && /^[a-z]/.test(node.openingElement.tagName.getText()))
      return node.children.every(child => unexplained(child))
    if (ts.isJsxSelfClosingElement(node)) return /^[a-z]/.test(node.tagName.getText())
    if (ts.isJsxText(node) || ts.isStringLiteralLike(node)) return !translated || empty(node.text)
    if (ts.isConditionalExpression(node)) return unexplained(node.whenTrue, translated) || unexplained(node.whenFalse, translated)
    if (ts.isParenthesizedExpression(node)) return unexplained(node.expression, translated)
    if (ts.isCallExpression(node) && node.arguments.length) {
      if (isInterfaceCall(node, checker)) return unexplained(node.arguments[0], true)
      const fn = checker.getResolvedSignature(node)?.declaration
      if (fn && ts.isFunctionDeclaration(fn) && fn.name?.text === 'display' &&
          fn.getSourceFile().fileName.replaceAll('\\', '/').endsWith('ui/i18n/slots.ts'))
        return unexplained(node.arguments[0])
    }
    return variants(checker.getTypeAtLocation(node)).some(t =>
      t.flags & (ts.TypeFlags.Any | ts.TypeFlags.Undefined | ts.TypeFlags.Null | ts.TypeFlags.BooleanLike) ||
      t.isStringLiteral() && (!translated || empty(t.value)))
  }
  for (const file of program.getSourceFiles()) {
    const path = relative('.', file.fileName).replaceAll('\\', '/')
    if (!path.startsWith('ui/') && !/^[^/]+\.tsx?$/.test(path)) continue
    function fail(node: ts.Node, message: string) {
      problems.push(path + ':' + (file.getLineAndCharacterOfPosition(node.getStart()).line + 1) + ' · ' + message)
    }
    // aria-disabled leaves dispatch enabled. Only these deliberate focus
    // targets guard their own activation. Ordinary controls must use the
    // native attribute or DisabledButton, even for a classified condition.
    function guarded(node: ts.Node) {
      const attr = ts.isJsxSpreadAttribute(node.parent) ? node.parent : node
      if (!ts.isJsxAttribute(attr) && !ts.isJsxSpreadAttribute(attr)) return false
      const tag = attr.parent.parent.tagName.getText()
      if (tag === 'Readout') return path === 'ui/DisabledButton.tsx' || path === 'ui/table/rewind.tsx'
      if (ts.isJsxSpreadAttribute(attr) && attr.expression.getText() === 'button') {
        return (tag === 'Anchor' && path === 'ui/table/Readout.tsx') ||
          (tag === 'button' && path === 'ui/cards/ChoiceTile.tsx')
      }
      return tag === 'button' && path === 'ui/cards/DeckOrder.tsx' &&
        ts.isJsxAttribute(attr) && attr.initializer?.getText() === '{atEdge}'
    }
    function check(node: ts.Node, key: string, type?: ts.Type) {
      const value = type && checker.getNonNullableType(type)
      if (!value || value.flags & ts.TypeFlags.Any || !checker.isTypeAssignableTo(value, disabled)) {
        fail(node, key + ' needs DisabledButton with a reason, pending(wait) or visibleLimit(bound, evidence)')
      } else if (key === 'aria-disabled' && !checker.isTypeAssignableTo(value, checker.getFalseType()) && !guarded(node)) {
        fail(node, 'aria-disabled does not stop activation. Use disabled or DisabledButton.')
      }
    }
    function spread(node: ts.Expression) {
      for (const type of variants(checker.getTypeAtLocation(node))) {
        if (type.flags & ts.TypeFlags.Any) fail(node, 'Cannot verify disabled attributes in an untyped spread')
        for (const key of keys) {
          const symbol = type.getProperty(key)
          const value = symbol ? checker.getTypeOfSymbolAtLocation(symbol, node) : type.getStringIndexType()
          if (value) check(node, key, value)
        }
      }
    }
    function visit(node: ts.Node) {
      if (ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node)) {
        for (const attr of node.attributes.properties) {
          if (ts.isJsxSpreadAttribute(attr)) spread(attr.expression)
          else {
            const key = attr.name.getText(), value = attr.initializer
            if (keys.includes(key)) {
              const expr = value && ts.isJsxExpression(value) ? value.expression : value
              check(attr, key, expr && checker.getTypeAtLocation(expr))
            }
          }
        }
        const component = checker.getSymbolAtLocation(node.tagName)
        const name = component && (component.flags & ts.SymbolFlags.Alias
          ? checker.getAliasedSymbol(component) : component).name
        if (name === 'DisabledButton') {
          const reason = node.attributes.properties.find(attr =>
            ts.isJsxAttribute(attr) && attr.name.getText() === 'reason')
          if (!reason || !ts.isJsxAttribute(reason) || !reason.initializer || unexplained(reason.initializer))
            fail(node, 'DisabledButton needs an explicit, specific localized reason')
        }
      }
      if (ts.isCallExpression(node)) {
        const call = node.expression
        const name = ts.isPropertyAccessExpression(call) ? call.name.text :
          ts.isIdentifier(call) ? call.text : ''
        if (name === 'createElement' && node.arguments.length >= 2) spread(node.arguments[1])
        if ((name === 'setAttribute' || name === 'toggleAttribute') && node.arguments[0] &&
            variants(checker.getTypeAtLocation(node.arguments[0])).some(t => t.isStringLiteral() && keys.includes(t.value)))
          fail(node, 'Declare disabled state on the control')
        if (node.arguments[0]?.kind === ts.SyntaxKind.TrueKeyword &&
            checker.getResolvedSignature(node)?.declaration?.getSourceFile() === helpers &&
            node.arguments.length === 1) fail(node, 'A permanent restriction is not a pending request')
      }
      if ((ts.isAsExpression(node) || ts.isTypeAssertionExpression(node)) && file !== helpers &&
          checker.getNonNullableType(checker.getTypeAtLocation(node.type)) === disabled)
        fail(node, 'Classify disabled state instead of casting it')
      if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.EqualsToken) {
        const target = node.left
        if (ts.isPropertyAccessExpression(target) || ts.isElementAccessExpression(target)) {
          const names = ts.isPropertyAccessExpression(target) ? [target.name.text] :
            variants(checker.getTypeAtLocation(target.argumentExpression)).map(t => t.isStringLiteral() ? t.value : '')
          if (names.some(key => key === 'disabled' || key === 'ariaDisabled') &&
              checker.getTypeAtLocation(target.expression).getProperty('setAttribute'))
            fail(node, 'Declare disabled state on the control')
        }
      }
      ts.forEachChild(node, visit)
    }
    visit(file)
  }
}
