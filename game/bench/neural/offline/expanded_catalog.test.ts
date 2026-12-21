import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, validate } from '../../../catalog.ts'
import { Match } from '../../../engine.ts'
import * as lists from '../../../lists.ts'
import { checkVisible } from './catalog_preflight.ts'
import { checkFrame, physicalMap, registration } from './expanded_catalog.ts'

const ids = Object.keys(cards).sort()
const map = physicalMap([...ids, 'a_historical', 'a_reboot'])
const pair = { corp: 'starter-corp', runner: 'starter-runner', seed: 'registration' }
const corp = lists.library[pair.corp], runner = lists.library[pair.runner]
const read = (p: unknown) => registration(p, { validate }, lists, map)

test('Additional prints append after all training rows, including in literal registrations', () => {
  const d = { ...corp, identity: 'a_reboot', cards: { hedge_fund: 2, a_historical: 1 } }
  assert.deepEqual(map.registration(d), { identity: 615, cards: [[614, 1], [226, 2]] })
  assert.throws(() => physicalMap([...ids, 'hedge_fund']), /Invalid physical/)
  assert.throws(() => map.registration({ ...d, identity: 'replay_only' }), /Unknown/)
  assert.throws(() => map.registration({ ...d, cards: { [cards.hedge_fund.code]: 1 } }), /Unknown/)
})

test('Either seat can submit a checked physical registration with the same semantics as a library key', () => {
  const presets = read(pair)
  for (const args of [{ corp }, { runner }, { corp, runner }]) assert.deepEqual(read({ ...pair, ...args }), presets)
  assert.throws(() => read({ ...pair, seed: ' ' }), /Invalid pair/)
  assert.throws(() => read({ ...pair, choices: [] }), /Invalid pair/)
  assert.throws(() => read({ ...pair, runner: 'constructor' }), /Unknown deck/)
  assert.throws(() => read({ ...pair, runner: 'spar-anarch' }), /Incompatible/)
  for (const deck of [corp, runner]) {
    const attempt = (d: unknown) => read({ ...pair, [deck.side]: d })
    assert.throws(() => attempt(deck === corp ? runner : corp), /shape/)
    assert.throws(() => attempt({ ...deck, printings: {} }), /shape/)
    assert.throws(() => attempt({ ...deck, cards: [] }), /shape/)
    assert.throws(() => attempt({ ...deck, cards: {} }), /Illegal deck/)
    assert.throws(() => attempt({ ...deck, identity: 'alias' }), /Unknown/)
    assert.throws(() => attempt({ ...deck, cards: { ...deck.cards, ['__proto__']: 1 } }), /Unknown/)
    for (const count of [-1, 0, 0.5, '1', true, null])
      assert.throws(() => attempt({ ...deck, cards: { [Object.keys(deck.cards)[0]]: count } }), /count/)
  }
})

test('A hidden face can lack a print, but unrecognized visible and hosted cards fail closed', () => {
  const game = new Match(pair.seed, corp, runner)
  const view = game.project(game.actingSeat)
  const back = { ...view.runner.identity, id: undefined }
  checkVisible({ ...view, focus: back }, map)
  checkVisible({ ...view, focus: { ...back, seenId: 'a_historical' } }, map)
  const hosted = [{ ...back, seenId: 'alias' }]
  assert.throws(() => checkVisible({ ...view, focus: { ...back, hosted } }, map), /Unknown/)
})

test('The acting seat receives no hidden labels, chosen action or outcome in its compact frame', () => {
  const row = new Int16Array(52 + 33 * 2 + 36 * 3)
  row.set([2, 3, -1, 0, 1])
  row.fill(-1, -2)
  checkFrame(row, 'runner', 3)
  assert.throws(() => checkFrame(row, 'corp', 3), /Unmasked/)
  assert.throws(() => checkFrame(row, 'runner', 2), /Unmasked/)
  for (const k of [2, 3, row.length - 2, row.length - 1]) {
    const leaked = row.slice()
    leaked[k] = 1
    assert.throws(() => checkFrame(leaked, 'runner', 3), /Unmasked/)
  }
})
