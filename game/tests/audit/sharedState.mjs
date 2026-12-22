import ts from 'typescript'

// Card IDs, printed titles and state keys use different punctuation, accents
// and casing. Match whole words, so "blackHatTurn" matches Black Hat but
// "credit" does not match a short card name inside it.
const words = s => s.normalize('NFKD').replace(/\p{M}/gu, '')
  .replace(/([a-z0-9])([A-Z])/g, '$1 $2').replace(/([A-Z])([A-Z][a-z])/g, '$1 $2')
  .toLowerCase().split(/[^a-z0-9]+/).filter(Boolean)

// These shared terms are also print names or acronyms (such as NEXT).
const mechanics = new Set(['breach', 'expose', 'lockdown', 'next', 'sacrifice', 'success', 'uninstall', 'window'])
const bags = new Set(['flags', 'marks', 'boosts', 'mod'])
const records = new Set(['Game', 'Match', 'Piece', 'Run', 'PlayerState', 'HeistRules', 'Definition', 'CardHints'])

export function sharedStateCheck(cards, checker) {
  // Include abbreviations previously shared across rules and the engine.
  const names = new Set(['burn', 'jeeves', 'patching', 'quarantine', 'warden'])
  for (const { id, title } of Object.values(cards)) {
    const parts = words(title.split(':')[0])
    // Include the short form of an acronym or numbered ice, without
    // treating every word in a multi-word card title as a reserved name.
    const short = /^[A-Z]{3,}\b|^[^ ]+ [0-9]+\./.test(title) ? parts[0] : undefined
    for (const key of [words(id).join(''), words(title).join(''), parts.join(''), short])
      if (key?.length >= 3 && !mechanics.has(key)) names.add(key)
  }
  function printed(key) {
    const parts = words(key.split(':')[0])
    for (let i = 0; i < parts.length; i++) {
      let name = ''
      for (let j = i; j < parts.length; j++) {
        name += parts[j]
        if (names.has(name)) return true
      }
    }
    return false
  }

  // Follow simple local aliases (const f = g.flags) and literal key
  // constants. A key derived solely from a runtime copy or server is data.
  const declaration = node => checker.getSymbolAtLocation(node)?.valueDeclaration
  function bag(node, seen = new Set()) {
    if (!node || seen.has(node)) return false
    seen.add(node)
    if (ts.isNonNullExpression(node) || ts.isParenthesizedExpression(node)) return bag(node.expression, seen)
    if (ts.isPropertyAccessExpression(node)) return bags.has(node.name.text)
    if (ts.isElementAccessExpression(node)) return bags.has(node.argumentExpression.text)
    if (!ts.isIdentifier(node)) return false
    if (bags.has(node.text)) return true
    const decl = declaration(node)
    if (decl && ts.isBindingElement(decl) && bags.has(decl.propertyName?.text)) return true
    return bag(decl?.initializer, seen)
  }
  function prefix(node, seen = new Set()) {
    if (!node || seen.has(node)) return
    seen.add(node)
    if (ts.isStringLiteralLike(node)) return node.text
    if (ts.isTemplateExpression(node)) return node.head.text
    if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.PlusToken)
      return prefix(node.left, seen)
    if (ts.isIdentifier(node)) return prefix(declaration(node)?.initializer, seen)
  }
  return node => {
    let key
    if (ts.isPropertyAccessExpression(node) && bag(node.expression)) key = node.name.text
    else if (ts.isElementAccessExpression(node) && bag(node.expression)) key = prefix(node.argumentExpression)
    else if (ts.isCallExpression(node) && ts.isPropertyAccessExpression(node.expression) && node.expression.name.text === 'mod')
      key = prefix(node.arguments[0])
    else if (ts.isPropertyAssignment(node) || ts.isShorthandPropertyAssignment(node)) {
      const owner = node.parent.parent
      if (bags.has(owner.name?.text) || ts.isBinaryExpression(owner) && bag(owner.left))
        key = ts.isComputedPropertyName(node.name) ? prefix(node.name.expression) : node.name.text
      else if (node.name.text === 'origin') key = prefix(node.initializer)
    } else if (ts.isBindingElement(node) && bag(node.parent.parent.initializer))
      key = (node.propertyName ?? node.name).text
    else if (ts.isPropertySignature(node) || ts.isPropertyDeclaration(node)) {
      const owner = ts.isTypeLiteralNode(node.parent) ? node.parent.parent : node.parent
      if (records.has(owner.name?.text)) key = node.name.text
    } else if (ts.isStringLiteral(node) && ts.isBinaryExpression(node.parent) &&
        ts.isPropertyAccessExpression(node.parent.left) && node.parent.left.name.text === 'origin') key = node.text
    if (key && printed(key)) return key
  }
}
