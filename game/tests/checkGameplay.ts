import ts from 'typescript'

// TypeScript checks the input types of choose, yes, pick, action, report and
// log. Also check the contents of the messages and the projection boundaries.
// A string smuggled into msg() after interpolation still type-checks.
export function checkGameplay(file: ts.SourceFile, problems: string[], keys: Map<string, string>) {
  const path = file.fileName
  const producer = path === 'engine.ts' || path.startsWith('engine/') || path.startsWith('heist/') || path === 'server/history.ts'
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
    if (!collect || !ts.isStringLiteralLike(n)) return
    const key = n.text
    if (key.startsWith('@')) {
      if (key === '@legacy' && producer && path !== 'server/history.ts')
        issue(n, 'Legacy messages are only for older recordings')
      return
    }
    const slots = Array.from(key.matchAll(/\{(\w+)\}/g), match => match[1]).sort()
    if (args) {
      const supplied = !named ? args.map((_, i) => String(i)).sort()
        : args[0] && ts.isObjectLiteralExpression(args[0]) && args[0].properties.every(p => p.name && ts.isIdentifier(p.name))
        ? args[0].properties.map(p => p.name!.getText()).sort() : undefined
      if (supplied && slots.join() !== supplied.join()) issue(n, 'Arguments do not match ' + key)
    }
    if (/[a-z]/i.test(key.replace(/\{\w+\}/g, ''))) keys.set(key, location(n))
  }
  function visit(n: ts.Node) {
    if (ts.isCallExpression(n)) {
      const name = n.expression.getText()
      const [first, ...rest] = n.arguments
      if (first && ['msg', 'L.msg', 'named', 'L.text'].includes(name)) checkKey(first, rest, name === 'named' || name === 'L.text')
      if (producer && first) {
        if (['paid', 'click', 'clickAction', 'ability', 'toolBreak'].includes(name)) checkKey(first)
        if (name === 'toolBreak' && rest[1]) checkKey(rest[1])
        if (name === 'paid' && rest[2]) checkKey(rest[2])
        // Penalty IDs are rule keys. The penalties table supplies their messages.
        if (name === 'identityAbility' && rest[1]) checkKey(rest[1])
        if (['legacyLog', 'legacyMessage', 'parseLog', 'recordedChoice'].includes(name) && path !== 'server/history.ts')
          issue(n, 'Do not parse gameplay prose at emission time')
      }
      const table = path.startsWith('ui/table/') || path.startsWith('ui/cards/')
      if (table && first && /^(?:t|tr|caption|prose|recordedCaption|language\.t|language\.caption)$/.test(name)) {
        if (ts.isPropertyAccessExpression(first) && (['prompt', 'pickHint', 'triggerText', 'playWarning', 'pickVerb', 'consequence'].includes(first.name.text) ||
            first.name.text === 'label' && (name.endsWith('caption') || ['a', 'action', 'choice', 'sub'].includes(first.expression.getText()))))
          issue(first, 'Render the structured message instead of translating the assembled text')
        if (/\/(DecisionPanel|TracePanel|PsiPanel|Subroutines|TriggerQueue|FundingPanel|CardChooser|DeckOrder|PickProgress|DiscardHand|ServerInstall|PrepareResponse|Cascade|DamageFeedback)\.tsx$/.test(path))
          checkKey(first, undefined, false, false)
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
