// Database and socket suites cannot run inside the isolated collector.
// Keep data-dependent traversals separate from parameterized input cases.
// A traversal obligates its native counterpart to check every step in the
// recorded operation. It never claims a fixed number of runtime hits.
import ts from 'typescript'
import { createRequire } from 'node:module'
import { accountCases } from './serverAccounts.mjs'
import { batchCases } from './serverBatches.mjs'
import { puzzleCases } from './serverPuzzles.mjs'

// Evaluate the same browser selectors as the original form submission.
// The coverage tool can load local, read-only data without evaluating the
// socket suite or starting its database. Retain both concrete requests.
function practiceCases(code) {
  for (const source of [
    'Object.keys(formats).filter(fixedList)',
    "for (const list of ['', ...pool.lists]) editions.add(formatId(pool, list))",
    'for (const { request, deck, bot } of [first, swapped])',
  ]) if (!code.includes(source)) throw Error('Review the Skirmish edition and seat selection')
  const load = createRequire(import.meta.url)
  const { fixedList, formats, formatId } = load('../../catalog.ts')
  const { historyPools } = load('../../formatHistory.ts')
  const { library } = load('../../lists.ts')
  const { initialPracticePair, practiceRules, practicePair, practiceSeats } = load('../../ui/practiceRules.ts')
  const initial = initialPracticePair(library, practiceRules(library, ''))
  const editions = new Set(Object.keys(formats).filter(fixedList))
  for (const pool of historyPools)
    for (const list of ['', ...pool.lists]) editions.add(formatId(pool, list))
  const selections = [...editions, undefined].map(format => {
    const pair = practicePair(library, initial, format ? { exact: format } : null)
    const first = practiceSeats(library, pair, format)
    return { format: format ?? 'own', seats: [first, practiceSeats(library, first.swapped, format)] }
  })
  return (_, path) => selections.map(({ format, seats }) => {
    if (!path.length) return { format }
    const [[at, index]] = path
    if (path.length !== 1 || at !== 'tests/server/skirmishPresets.test.ts:34:5' || !seats[index])
      throw Error('Unexpected Skirmish seat traversal')
    const { request, key, against } = seats[index]
    return { format, side: request.side, key, against }
  })
}

const traversals = new Map([
  ['tests/server/position.test.ts:165:3', 'for (const board of Object.values(base.boards))'],
  ['tests/server/heist.test.ts:111:5', 'for (let i = 0; i < 300 && !lab.winner; i++)'],
  ['tests/server/heist.test.ts:357:3', 'for (const row of after)'],
  ['tests/server/playback.test.ts:88:3', 'for (let i = 0; ; i++)'],
  ['tests/server/playback.test.ts:183:5', 'for (const { move, board } of steps)'],
  ['tests/server/playback.test.ts:191:5', 'for (const [i, view] of views.entries())'],
  ['tests/server/preparedResponses.test.ts:142:5', 'for (const view of tape.views)'],
  ['tests/server/playback.test.ts:399:3', 'for (const step of rows)'],
  ['tests/server/playback.test.ts:615:5', 'for (const { step, board: patch } of page.steps)'],
  ['tests/server/spectating.test.ts:228:3', 'for (const step of page.steps)'],
  ['tests/server/spectatorProjection.test.ts:208:7', 'for (const view of views)'],
])
const rewards = 'tests/server/heist.test.ts:160:5'

// Keep the dynamic bundle names as test inputs. Verify the arrays used
// as the reference oracle before expanding loops over parsed HTML.
function releaseCases(at, header, code) {
  if (!at.startsWith('tests/media/files.test.ts:')) return
  const modules = ['ai', 'importReplay', 'pages']
  if (header === "for (const path of ['/', '/index.html', ...targets.keys()])") {
    const guides = [...code.matchAll(/\['(\/guides\/[^']+)', '[^']+'\]/g)].map(m => m[1])
    if (guides.length !== 3) throw Error('Review the public guide links')
    return ['/', '/index.html', ...guides].map(path => ({ path }))
  }
  if (header === 'for (const [, name, hash] of refs)' || at.endsWith(':267:5')) {
    if (!code.includes("assert.deepEqual(refs.map(m => m[1]).sort(), ['ai', 'importReplay', 'pages'])"))
      throw Error('Review the lazy modules in the app shell')
    if (header === 'for (const [, name, hash] of refs)') return modules.map(name => ({ name }))
    if (header !== "for (const stale of [path.replace(hash, '0'.repeat(64)) + '?retry=1', path + '?v=old'])")
      throw Error('Review stale module requests')
    return modules.flatMap(name => ['wrong digest with retry', 'unexpected query'].map(stale => ({ name, stale })))
  }
}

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
      if (open.has(at)) {
        if (at === 'tests/server/position.test.ts:303:3' && header === 'for (const held of restored.turnChoices!)') {
          if (!code.slice(0, start).includes("game.turnChoices = (['scoreLock', 'scoreRezLock'] as const).map(rule =>"))
            throw Error('Review the two held installation declarations')
          keys.set(at, [{ held: 'scoreLock' }, { held: 'scoreRezLock' }])
        }
        if (at === 'tests/server/continuations.test.ts:307:3' &&
          header === "for (const [index, kind] of ['bid', 'bid', 'funding-source', 'funding-source', 'bid', 'bid'].entries())")
          keys.set(at, ['bid', 'bid', 'funding-source', 'funding-source', 'bid', 'bid'].map((kind, index) => ({ index, kind })))
        if (at === 'tests/server/continuations.test.ts:427:3' &&
          header === "for (const [rev, side] of (['corp', 'runner', 'corp'] as const).entries())")
          keys.set(at, ['corp', 'runner', 'corp'].map((side, rev) => ({ rev, side })))
        const cases = releaseCases(at, header, code) ?? accountCases(at, header, code.slice(0, start)) ?? batchCases(at, header, n) ??
          puzzleCases(at, header, code.slice(0, start))
        if (cases) keys.set(at, cases)
      }
      if (open.has(at) && header === 'for (const game of games.slice(1))' &&
          ['tests/server/decisionOrder.test.ts:39:3', 'tests/server/decisionOrder.test.ts:47:5'].includes(at)) {
        if (!code.slice(0, start).includes('const games = [original, deal(reordered), restored]'))
          throw Error('Review reordered deck inputs in ' + file)
        keys.set(at, [{ game: 'reordered' }, { game: 'restored' }])
      }
      if (open.has(at) && at === 'tests/server/skirmishPresets.test.ts:26:3' &&
          header === 'for (const format of [...editions, undefined])') keys.set(at, practiceCases(code))
      if (open.has(at) && at === 'tests/server/opponentSteps.test.ts:29:3' &&
          header === 'for (const snap of await Promise.all([local, remote]))')
        keys.set(at, [{ snap: 'local' }, { snap: 'remote' }])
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
      // Mitosis resolves the first install before asking about a second.
      if (open.has(at) && at === 'tests/server/printedRules.test.ts:527:5' && header === 'for (const p of targets)') {
        keys.set(at, ({ more }) => {
          if (typeof more !== 'boolean') throw Error('Review Mitosis install branch')
          return Array.from({ length: more ? 2 : 1 }, (_, target) => ({ target }))
        })
      }
      if (open.has(at) && at === 'tests/server/printedRules.test.ts:554:3' && header === 'for (const drawn of top.slice(1))') {
        if (!code.slice(0, start).includes('const top = restored.runner.deck.slice(0, 3)'))
          throw Error('Review the Class Act draw in ' + file)
        keys.set(at, [{ drawn: 1 }, { drawn: 2 }])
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
      const expression = ts.isForOfStatement(n) && n.expression
      const list = expression && ts.isAsExpression(expression) && expression.type.getText() === 'const'
        ? expression.expression : expression
      if (open.has(at) && !keys.has(at) && list && ts.isArrayLiteralExpression(list) &&
          list.elements.length && !list.elements.some(e => ts.isSpreadElement(e))) {
        const inputs = list.elements.map(e => e.getText())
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
      const params = typeof values === 'function' ? values(a.params, a.path, a.at) : values
      if (!params) return [a]
      return params.map((values, index) => ({
        at: a.at, params: { ...a.params, ...values }, path: [...a.path, [a.unresolved, index]],
      }))
    })
  }
}
