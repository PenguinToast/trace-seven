import ts from 'typescript'
import { checkInterface, rawCardName, slotKind } from './checkInterface.ts'
import { literalCardNames } from '../ui/i18n/cards.ts'

const variants = (type: ts.Type) => type.isUnion() ? type.types : [type]
const sourceOf = (node: ts.Node) => node.getSourceFile().fileName.replaceAll('\\', '/')
const isMessage = (type: ts.Type) => type.getProperty('key')?.declarations?.some(
  d => sourceOf(d).endsWith('engine/messageFormat.ts'))

// Use the resolved signatures, including imports, namespaces and aliases.
// Message is also the wire type, so old records still accept literal strings.
// New producers must say which text comes from a public printing, a catalog
// lookup or literal data. This check never inspects player data at runtime.
export function checkGameplay(path: string, file: ts.SourceFile, problems: string[], keys: Map<string, string>, checker: ts.TypeChecker) {
  const archive = path === 'server/history.ts' || path === 'server/archiveLogs.ts'
  const producer = archive || path === 'engine.ts' || /^(engine|ai|heist|server|story|puzzles)\//.test(path)
  // These adapters read historical records and reconstruct their old shape.
  if (/^engine\/(legacyMessages|legacyLog|promoteReplay|messageFormat)\.ts$/.test(path)) return
  const adapter = /^engine\/(legacyCardCaptions|historicalActions|replayPhraseMap|replayLogPhrases)\.ts$/.test(path)
  const location = (n: ts.Node) => path + ':' + (file.getLineAndCharacterOfPosition(n.getStart()).line + 1)
  const issue = (n: ts.Node, reason: string) => problems.push(location(n) + ' · ' + reason)
  const typeOf = (n: ts.Expression) => {
    const value = ts.isShorthandPropertyAssignment(n.parent) && checker.getShorthandAssignmentValueSymbol(n.parent)
    return value ? checker.getTypeOfSymbolAtLocation(value, n) : checker.getTypeAtLocation(n)
  }
  function checkKey(n: ts.Expression, supplied?: string[], required = false) {
    const type = typeOf(n)
    for (const variant of variants(type)) {
      if (!variant.isStringLiteral()) {
        if (slotKind(variant) === 'catalog') continue
        if (required || variant.flags & ts.TypeFlags.StringLike)
          issue(n, 'Use a fixed message key, or catalogKey for a reviewed vocabulary lookup')
        continue
      }
      const key = variant.value
      if (key.startsWith('@')) {
        if (key === '@legacy' && (!producer || archive) || key === '@card' && path === 'catalog.ts' ||
            key === '@join' && path === 'engine/messages.ts') continue
        issue(n, 'Use the message constructor for ' + key)
        continue
      }
      const slots = [...new Set(Array.from(key.matchAll(/\{(\w+)\}/g), match => match[1]))].sort()
      if (supplied && slots.join() !== supplied.join()) issue(n, 'Arguments do not match ' + key)
      if (/[a-z]/i.test(key.replace(/\{\w+\}/g, ''))) keys.set(key, location(n))
    }
  }
  function collectLiteral(n: ts.Expression) {
    if (ts.isConditionalExpression(n)) {
      collectLiteral(n.whenTrue)
      collectLiteral(n.whenFalse)
    } else if (ts.isParenthesizedExpression(n)) collectLiteral(n.expression)
    else if (ts.isStringLiteralLike(n)) checkKey(n)
  }
  function checkSlot(n: ts.Expression, type: ts.Type) {
    for (const v of variants(type)) {
      if (v.flags & ts.TypeFlags.NumberLike || isMessage(v) || slotKind(v) === 'opaque') continue
      if (v.isStringLiteral()) {
        const name = literalCardNames(v.value)[0]
        if (name) issue(n, 'Use a public card slot for ' + name)
        continue
      }
      issue(n, 'Use a public card reference, structured message, number or explicitly opaque data')
      break
    }
  }
  function checkMessage(key: ts.Expression, args: ts.Expression[], named: boolean) {
    const internal = typeOf(key)
    if (internal.isStringLiteral() && internal.value.startsWith('@')) {
      // A UI fallback may relay text only when no structured counterpart
      // was recorded. Never put freshly assembled prose in @legacy.
      if (internal.value === '@legacy' && !archive) {
        const call = key.parent
        const expr = ts.isConditionalExpression(call.parent) ? call.parent : call
        const parent = ts.isParenthesizedExpression(expr.parent) ? expr.parent.parent : expr.parent
        const fallback = ts.isBinaryExpression(parent) && parent.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken
        const priorPrice = path === 'ui/table/presentation.ts' && args[0]?.getText() === 'q.otherCost'
        if (!(fallback || priorPrice) || !args[0] || !(ts.isIdentifier(args[0]) || ts.isPropertyAccessExpression(args[0]) ||
            ts.isElementAccessExpression(args[0])) || rawCardName(args[0], checker)) issue(key, 'Relay only recorded text without a structured message in @legacy')
      }
      checkKey(key, undefined, true)
      return
    }
    if (named && args.length) {
      for (const object of variants(typeOf(args[0]))) {
        if (object.getStringIndexType() || object.getNumberIndexType() || object.flags & (ts.TypeFlags.Any | ts.TypeFlags.Unknown))
          issue(args[0], 'Use named slots with a known shape')
        const fields = checker.getPropertiesOfType(object)
        for (const field of fields) checkSlot(args[0], checker.getTypeOfSymbolAtLocation(field, args[0]))
        checkKey(key, fields.map(f => f.name).sort(), true)
      }
    } else {
      for (const arg of args) checkSlot(arg, typeOf(arg))
      checkKey(key, args.map((_, i) => String(i)).sort(), true)
    }
  }
  function visit(n: ts.Node) {
    if ((ts.isAsExpression(n) || ts.isTypeAssertionExpression(n)) &&
        path !== 'engine/messageFormat.ts' && path !== 'ui/i18n/slots.ts' && path !== 'ui/i18n/cards.ts' &&
        variants(typeOf(n)).some(type => slotKind(type)))
      issue(n, 'Use the text resolver instead of asserting a slot type')
    if (ts.isCallExpression(n)) {
      const name = n.expression.getText()
      const [first, ...rest] = n.arguments
      const declaration = checker.getResolvedSignature(n)?.declaration
      if (first && declaration && sourceOf(declaration).endsWith('engine/messageFormat.ts') && ts.isFunctionDeclaration(declaration)) {
        const constructor = declaration.name?.text
        if (constructor === 'msg' || constructor === 'named') {
          if (adapter) collectLiteral(first)
          else checkMessage(first, rest, constructor === 'named')
        }
        // checkLanguages inspects these wrappers on the interface side.
        if (/^(engine|ai|story)\//.test(path) && path !== 'story/coach.ts' &&
            (constructor === 'opaque' || constructor === 'catalogKey')) checkInterface(n, checker, problems, false)
      }
      if (producer && first) {
        // The primary offer and cost are Message-typed. The optional
        // short verb passed to rig.paid is still a vocabulary string.
        if (declaration && ts.isFunctionDeclaration(declaration) && declaration.name?.text === 'paid' &&
            sourceOf(declaration).endsWith('/rig.ts') && rest[2]) checkKey(rest[2])
        if (['legacyLog', 'legacyMessage', 'parseLog', 'recordedChoice'].includes(name) && !archive)
          issue(n, 'Do not parse gameplay prose at emission time')
      }
      const table = path.startsWith('ui/table/') || path.startsWith('ui/cards/')
      if (table && first && /^(?:t|tr|prose|language\.t)$/.test(name)) {
        if (ts.isPropertyAccessExpression(first) && (['prompt', 'pickHint', 'triggerText', 'playWarning', 'pickVerb', 'consequence'].includes(first.name.text) ||
            first.name.text === 'label' && ['a', 'action', 'choice', 'sub'].includes(first.expression.getText())))
          issue(first, 'Render the structured message instead of translating the assembled text')
        // Keep the previous fixed action-caption inventory as well as the
        // interface-wide checks on computed keys and arguments.
        if (name !== 'prose' && /\/(DecisionPanel|TracePanel|PsiPanel|Subroutines|TriggerQueue|FundingPanel|CardChooser|DeckOrder|PickProgress|DiscardHand|ServerInstall|PrepareResponse|Cascade|DamageFeedback|DamageChoices|EffectChoices|AbilityButton)\.tsx$/.test(path))
          collectLiteral(first)
      }
    }
    if (producer && ts.isPropertyAssignment(n)) {
      const name = n.name.getText()
      if ((path === 'engine.ts' || /^(engine|heist)\//.test(path)) &&
          ['prompt', 'pickHint'].includes(name) && (ts.isStringLiteralLike(n.initializer) || ts.isTemplateExpression(n.initializer)))
        issue(n, 'Supply a structured question or use promptFields/hintFields')
      if (['declineLabel', 'pickVerb', 'verb', 'stealLabel', 'trashDiscount', 'remainder'].includes(name) &&
          !(name === 'pickVerb' && ts.isObjectLiteralExpression(n.parent) && checker.getTypeAtLocation(n.parent).getProperty('pickVerbMessage'))) {
        if (path.startsWith('engine/cards/') || path === 'engine/api.ts') checkKey(n.initializer)
        else collectLiteral(n.initializer)
      }
    }
    if (!adapter && path !== 'engine/messages.ts' && ts.isObjectLiteralExpression(n) && n.properties.some(p =>
        p.name && (ts.isIdentifier(p.name) || ts.isStringLiteral(p.name)) && p.name.text === 'key')) {
      const type = checker.getContextualType(n)
      if (type && variants(type).some(isMessage)) {
        // Compact clauses retain all original slots and change only the key.
        const [base, key] = n.properties
        if (n.properties.length === 2 && ts.isSpreadAssignment(base) && ts.isPropertyAssignment(key))
          checkKey(key.initializer, undefined, true)
        else issue(n, 'Construct structured messages with msg or named')
      }
    }
    ts.forEachChild(n, visit)
  }
  visit(file)
}
