// Database and socket suites cannot run inside the isolated collector.
// Keep data-dependent traversals separate from parameterized input cases.
// A traversal obligates its native counterpart to check every step in the
// recorded operation. It never claims a fixed number of runtime hits.
import ts from 'typescript'

const traversals = new Map([
  ['tests/server/heist.test.ts:111:5', 'for (let i = 0; i < 300 && !lab.winner; i++)'],
  ['tests/server/heist.test.ts:357:3', 'for (const row of after)'],
])
const rewards = 'tests/server/heist.test.ts:160:5'

export function serverCases(file, code, sites) {
  const open = new Set(sites.flatMap(s => s.scenarios.flatMap(c => c.assertions
    .map(a => a.unresolved).filter(Boolean))))
  if (!open.size) return
  const keys = new Map()
  const tree = ts.createSourceFile(file, code, ts.ScriptTarget.Latest, true)
  function visit(n) {
    if (ts.isForOfStatement(n) || ts.isForStatement(n)) {
      const start = n.getStart()
      const { line, character } = tree.getLineAndCharacterOfPosition(start)
      const at = file + ':' + (line + 1) + ':' + (character + 1)
      const header = code.slice(start, n.statement.getStart()).trim()
      if (open.has(at) && at === 'tests/server/puzzles.test.ts:269:5' && header === 'for (const kind of sequence)') {
        const statement = n.parent.statements?.[n.parent.statements.indexOf(n) - 1]
        const sequence = ts.isVariableStatement(statement) && statement.declarationList.declarations[0]
        const condition = sequence?.initializer
        if (sequence?.name.getText() !== 'sequence' || !ts.isConditionalExpression(condition) ||
            condition.condition.getText() !== "side === 'corp'") throw Error('Review solver opening sequence')
        const choices = [condition.whenTrue, condition.whenFalse].map(branch => {
          if (!ts.isArrayLiteralExpression(branch) || !branch.elements.every(ts.isStringLiteral))
            throw Error('Expected an explicit opening on each side')
          return branch.elements.map(({ text }) => ({ kind: text }))
        })
        keys.set(at, ({ side }) => {
          if (side !== 'corp' && side !== 'runner') throw Error('Unresolved solver seat')
          return choices[side === 'corp' ? 0 : 1]
        })
      }
      if (open.has(at) && traversals.get(at) === header)
        keys.set(at, [{ traversal: header }])
      if (open.has(at) && at === rewards && header === 'for (const card of finale.heist!.loot)') {
        const list = '[request.reward, intoRelay.reward, toHQ.reward]'
        if (!code.slice(0, start).trimEnd().endsWith('assert.deepEqual(finale.heist!.loot, ' + list + ')'))
          throw Error('Review final loot order in ' + file)
        keys.set(at, ['request.reward', 'intoRelay.reward', 'toHQ.reward'].map(card => ({ card })))
      }
      // Preserve the exact expression of each explicit input, including
      // undefined, relative revisions and structured invalid payloads.
      if (open.has(at) && ts.isForOfStatement(n) && ts.isArrayLiteralExpression(n.expression) &&
          n.expression.elements.length && !n.expression.elements.some(e => ts.isSpreadElement(e))) {
        const inputs = n.expression.elements.map(e => e.getText())
        if (new Set(inputs).size === inputs.length)
          keys.set(at, inputs.map(expression => ({ ['@' + at]: { expression } })))
      }
    }
    ts.forEachChild(n, visit)
  }
  visit(tree)
  for (const site of sites) for (const c of site.scenarios) {
    c.assertions = c.assertions.flatMap(a => {
      const values = keys.get(a.unresolved)
      const params = typeof values === 'function' ? values(a.params) : values
      if (!params) return [a]
      return params.map((values, index) => ({
        at: a.at, params: { ...a.params, ...values }, path: [...a.path, [a.unresolved, index]],
      }))
    })
  }
}
