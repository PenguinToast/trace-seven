// Static database tests. Expand only explicit array inputs and calls to
// the local action helper. The server itself is never evaluated here.
import ts from 'typescript'
import { readFileSync } from 'node:fs'

function deckInputs(list) {
  if (!ts.isArrayLiteralExpression(list)) throw Error('Review deck preference cases')
  return list.elements.flatMap(entry => {
    if (!ts.isSpreadElement(entry)) return [{ deckPrefs: entry.getText() }]
    const call = entry.expression
    const mapper = ts.isCallExpression(call) && call.arguments[0]
    const source = ts.isCallExpression(call) && call.expression
    if (!source || !ts.isPropertyAccessExpression(source) || source.name.text !== 'map' ||
        !ts.isArrayLiteralExpression(source.expression) || !mapper || !ts.isArrowFunction(mapper))
      throw Error('Review mapped deck preference cases')
    return source.expression.elements.map(element => ({ map: mapper.getText(), input: element.getText() }))
  })
}

function actions(loop) {
  let root = loop
  while (root.parent && !ts.isSourceFile(root.parent)) root = root.parent
  if (!ts.isExpressionStatement(root) || !root.getText().startsWith('test('))
    throw Error('Missing rewards test body')
  const moves = []
  const prints = new Map()
  function value(node) {
    if (ts.isStringLiteral(node)) return node.text
    if (ts.isIdentifier(node) && prints.has(node.text)) return prints.get(node.text)
    throw Error('Review reward action ' + node.getText())
  }
  function visit(node) {
    if (ts.isVariableDeclaration(node) && ts.isIdentifier(node.name) && node.initializer &&
        ts.isStringLiteral(node.initializer)) prints.set(node.name.text, node.initializer.text)
    if (ts.isCallExpression(node) && node.expression.getText() === 'act') {
      const call = loop.getSourceFile().getLineAndCharacterOfPosition(node.getStart()).line + 1
      const rows = [node.arguments]
      if (node.arguments.some(ts.isSpreadElement)) {
        let parent = node.parent
        while (parent && !ts.isForOfStatement(parent)) parent = parent.parent
        if (!parent || parent.initializer.getText() !== 'const moves' ||
            !ts.isArrayLiteralExpression(parent.expression) || node.arguments[0].getText() !== '...moves')
          throw Error('Review the reward branches at ' + call)
        rows.length = 0
        for (const path of parent.expression.elements) {
          if (!ts.isArrayLiteralExpression(path)) throw Error('Expected a literal reward path')
          rows.push([...path.elements, ...node.arguments.slice(1)])
        }
      }
      for (const [branch, row] of rows.entries()) {
        for (const [step, item] of row.entries()) moves.push({ call, branch, step, action: value(item) })
      }
    }
    ts.forEachChild(node, visit)
  }
  visit(root)
  if (!moves.length) throw Error('Missing reward actions')
  return moves
}

// Read the reference command table without loading the server or any
// transport. An unfamiliar initializer requires an explicit policy review.
function tracedCommands() {
  const groups = new Map()
  for (const source of ['archiveCommands', 'commands']) {
    const name = source + '.ts'
    const body = readFileSync(new URL('../../server/' + name, import.meta.url), 'utf8')
    const tree = ts.createSourceFile(name, body, ts.ScriptTarget.Latest, true)
    for (const statement of tree.statements.filter(ts.isVariableStatement)) {
      for (const row of statement.declarationList.declarations) {
        const id = row.name.getText()
        if (!['archiveOperations', 'adminOperations', 'operations'].includes(id)) continue
        const object = ts.isAsExpression(row.initializer) ? row.initializer.expression : row.initializer
        if (!ts.isObjectLiteralExpression(object)) throw Error('Review the command registry')
        groups.set(id, object.properties.flatMap(p => {
          if (ts.isSpreadAssignment(p) && groups.has(p.expression.getText()))
            return groups.get(p.expression.getText())
          if (ts.isPropertyAssignment(p) && ts.isIdentifier(p.name)) return p.name.text
          throw Error('Review the command entry ' + p.getText())
        }))
      }
    }
  }
  const names = groups.get('operations')
  if (!names?.length || names.length !== new Set(names).size) throw Error('Review the command names')
  return names.map(op => ({ op }))
}

const telemetryOutputs = new Map([
  ['tests/server/gameTelemetry.test.ts:139:3', 'for (const body of [exported, ...traces])'],
  ['tests/server/gameTelemetry.test.ts:197:3', 'for (const span of spans)'],
  ['tests/server/telemetry.test.ts:31:5', 'for (const { value } of metric.dataPoints)'],
  ['tests/server/tracing.test.ts:267:3', 'for (const span of spans)'],
])

export function batchCases(at, header, loop) {
  if (telemetryOutputs.get(at) === header) return [{ traversal: header }]
  if (at === 'tests/server/tracing.test.ts:27:3' && header === 'for (const op of commandNames)')
    return tracedCommands()
  if (at === 'tests/server/tracing.test.ts:200:3' && header === 'for (const { attributes } of spans)') {
    if (!loop.getSourceFile().text.slice(0, loop.getStart()).includes('assert.equal(spans.length, 72)'))
      throw Error('Review trace burst length')
    return Array.from({ length: 72 }, (_, span) => ({ span }))
  }
  if (at === 'tests/server/historicalDecks.test.ts:107:3' && header.startsWith('for (const deckPrefs of ['))
    return deckInputs(loop.expression)
  if (at === 'tests/server/rewards.test.ts:146:7' && header === 'for (const kind of kinds)' ||
      at === 'tests/server/rewards.test.ts:254:5' && header === 'for (const move of moves)')
    return actions(loop)
}
