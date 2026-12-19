import ts from 'typescript'
import { literalCardNames } from '../ui/i18n/cards.ts'
import { systems } from '../heist/systems.ts'

// A standalone Heist system name is itself the printing's translation key.
const systemKeys = new Set<string>(Object.values(systems).map(system => system.name))

// Also catch a const, a shorthand property or a choice between literal
// names. Do not guess about an unbounded string (it may be player input).
export function embeddedCardName(n: ts.Expression, checker: ts.TypeChecker, key = false) {
  if (ts.isStringLiteralLike(n)) return literalCardNames(n.text)[0]
  const value = ts.isShorthandPropertyAssignment(n.parent) && checker.getShorthandAssignmentValueSymbol(n.parent)
  const type = value ? checker.getTypeOfSymbolAtLocation(value, n) : checker.getTypeAtLocation(n)
  for (const variant of type.isUnion() ? type.types : [type]) {
    if (variant.isStringLiteral()) {
      if (key && systemKeys.has(variant.value)) continue
      const [name] = literalCardNames(variant.value)
      if (name) return name
    }
  }
}

export function messageValues(object: ts.ObjectLiteralExpression) {
  return object.properties.flatMap<ts.Expression>(prop => ts.isPropertyAssignment(prop)
    ? [prop.initializer] : ts.isShorthandPropertyAssignment(prop) ? [prop.name] : [])
}

// TypeScript checks the input types of choose, yes, pick, action, report and
// log. Also check the contents of the messages and the projection boundaries.
// A string smuggled into msg() after interpolation still type-checks.
export function checkGameplay(path: string, file: ts.SourceFile, problems: string[], keys: Map<string, string>, checker: ts.TypeChecker) {
  const archive = path === 'server/history.ts' || path === 'server/archiveLogs.ts'
  const producer = archive || path === 'engine.ts' || path.startsWith('engine/') || path.startsWith('heist/')
  if (/\/(legacyMessages|legacyLog|promoteReplay)\.ts$/.test(path)) return
  const location = (n: ts.Node) => path + ':' + (file.getLineAndCharacterOfPosition(n.getStart()).line + 1)
  const issue = (n: ts.Node, reason: string) => problems.push(location(n) + ' · ' + reason)
  function checkKey(n: ts.Expression, args?: readonly ts.Expression[], named = false, collect = true): void {
    if (ts.isConditionalExpression(n)) {
      checkKey(n.whenTrue, args, named, collect)
      checkKey(n.whenFalse, args, named, collect)
      return
    }
    if (ts.isParenthesizedExpression(n)) return checkKey(n.expression, args, named, collect)
    if (ts.isTemplateExpression(n) || ts.isBinaryExpression(n) && n.operatorToken.kind === ts.SyntaxKind.PlusToken) {
      issue(n, 'Use a fixed gameplay key with separate arguments')
      return
    }
    if (!collect) return
    if (!ts.isStringLiteralLike(n)) {
      const name = path !== 'engine/historicalActions.ts' && embeddedCardName(n, checker, true)
      if (name) issue(n, 'Use a public card slot for ' + name)
      return
    }
    const key = n.text
    if (key.startsWith('@')) {
      if (key === '@legacy' && producer && !archive)
        issue(n, 'Legacy messages are only for older recordings')
      return
    }
    const slots = Array.from(key.matchAll(/\{(\w+)\}/g), match => match[1]).sort()
    if (args) {
      const supplied = !named ? args.map((_, i) => String(i)).sort()
        : args[0] && ts.isObjectLiteralExpression(args[0]) && args[0].properties.every(p => p.name && ts.isIdentifier(p.name))
        ? args[0].properties.map(p => p.name!.getText()).sort() : undefined
      if (supplied && slots.join() !== supplied.join()) issue(n, 'Arguments do not match ' + key)
      // An ordinary string argument stays opaque. Check authored rule
      // literals here, never user-supplied values at render time.
      if ((producer || path.startsWith('ai/') || path === 'catalog.ts') && !archive && path !== 'engine/historicalActions.ts') {
        const values = named && args[0] && ts.isObjectLiteralExpression(args[0])
          ? messageValues(args[0]) : args
        for (const value of values) {
          if (embeddedCardName(value, checker) ||
              (ts.isPropertyAccessExpression(value) && value.name.text === 'title' && path !== 'engine/puzzle.ts'))
            issue(value, 'Use a public card slot instead of a literal title in ' + key)
        }
      }
    }
    if (/[a-z]/i.test(key.replace(/\{\w+\}/g, ''))) keys.set(key, location(n))
  }
  function visit(n: ts.Node) {
    // aria-disabled alone does not stop a click or a shortcut. Only the
    // shared explanation should create one for a blocked command. Existing
    // selection tiles, reorder bounds and pending Undo have other semantics.
    if (ts.isJsxAttribute(n) && n.name.getText() === 'aria-disabled') {
      const tag = n.parent.parent.tagName.getText()
      if (!(tag === 'Readout' && (path === 'ui/DisabledButton.tsx' || path === 'ui/table/rewind.tsx')) &&
          !(tag === 'button' && path === 'ui/cards/DeckOrder.tsx'))
        issue(n, 'Use DisabledButton for a blocked action')
    }
    if (ts.isPropertyAssignment(n) && ts.isStringLiteral(n.name) && n.name.text === 'aria-disabled' &&
        path !== 'ui/cards/CardChooser.tsx' && path !== 'ui/table/DiscardHand.tsx')
      issue(n, 'Do not pass aria-disabled through command props. Use DisabledButton')
    if (ts.isJsxAttribute(n) && n.name.getText() === 'disabled' &&
        n.parent.parent.tagName.getText() === 'button' &&
        (!n.initializer || n.initializer.getText() === '{true}') && path !== 'ui/table/EffectChoices.tsx')
      issue(n, 'Use DisabledButton to explain an unavailable action')
    if (ts.isCallExpression(n)) {
      const name = n.expression.getText()
      const [first, ...rest] = n.arguments
      if (first && ['msg', 'L.msg', 'named', 'L.text'].includes(name)) checkKey(first, rest, name === 'named' || name === 'L.text')
      if (producer && first) {
        if (['paid', 'click', 'clickAction', 'ability', 'toolBreak', 'describe'].includes(name)) checkKey(first)
        if (name === 'toolBreak' && rest[1]) checkKey(rest[1])
        if (name === 'customBreak' && rest[2]) checkKey(rest[2])
        if (name === 'paid' && rest[2]) checkKey(rest[2])
        // Penalty IDs are rule keys. The penalties table supplies their messages.
        if (name === 'identityAbility' && rest[1]) checkKey(rest[1])
        if (['legacyLog', 'legacyMessage', 'parseLog', 'recordedChoice'].includes(name) && !archive)
          issue(n, 'Do not parse gameplay prose at emission time')
      }
      const table = path.startsWith('ui/table/') || path.startsWith('ui/cards/')
      if (table && first && /^(?:t|tr|prose|language\.t)$/.test(name)) {
        if (ts.isPropertyAccessExpression(first) && (['prompt', 'pickHint', 'triggerText', 'playWarning', 'pickVerb', 'consequence'].includes(first.name.text) ||
            first.name.text === 'label' && ['a', 'action', 'choice', 'sub'].includes(first.expression.getText())))
          issue(first, 'Render the structured message instead of translating the assembled text')
        if (/\/(DecisionPanel|TracePanel|PsiPanel|Subroutines|TriggerQueue|FundingPanel|CardChooser|DeckOrder|PickProgress|DiscardHand|ServerInstall|PrepareResponse|Cascade|DamageFeedback|DamageChoices|EffectChoices|AbilityButton)\.tsx$/.test(path))
          checkKey(first, undefined, false, name !== 'prose')
      }
    }
    if (producer && ts.isPropertyAssignment(n)) {
      const name = n.name.getText()
      if (['prompt', 'pickHint'].includes(name) && (ts.isStringLiteralLike(n.initializer) || ts.isTemplateExpression(n.initializer)))
        issue(n, 'Supply a structured question or use promptFields/hintFields')
      if (['declineLabel', 'pickVerb', 'verb', 'stealLabel', 'trashDiscount'].includes(name)) checkKey(n.initializer)
    }
    ts.forEachChild(n, visit)
  }
  visit(file)
}
