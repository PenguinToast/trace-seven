import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, decks, type Deck } from '../../../catalog.ts'
import { Match } from '../../../engine.ts'
import { auditor } from '../../rust/audit.ts'
import { checkVisible, currentTape, trainingMap } from './catalog_preflight.ts'

const primary = Object.keys(cards)
const extra = { ...cards.hedge_fund, id: 'a_historical_print', formats: ['unlimited'] }
const expanded = { ...cards, [extra.id]: extra }
const deck = decks['starter-corp']

test('The checkpoint keeps its one-based print order across catalog and ban-list changes', () => {
  const base = trainingMap(primary, cards)
  const candidate = trainingMap([...primary].reverse(), { ...expanded, hedge_fund: { ...cards.hedge_fund, formats: [] } })
  assert.equal(candidate.index('hedge_fund'), 226)
  assert.equal(candidate.index('sure_gamble'), 512)
  assert.equal(candidate.index('a_teia_ip_recovery'), 1)
  assert.equal(candidate.overflow, 1)
  assert.equal(candidate.aliases, 612)
  assert.deepEqual(candidate.registration(deck), base.registration(deck))
  assert.throws(() => candidate.registration({ ...deck, identity: extra.id }), /Unregistered/)
  assert.throws(() => candidate.registration({ ...deck, cards: { [extra.id]: 1 } }), /Unregistered/)
})

test('Replacing a print, changing its side, or admitting an unregistered Standard print fails closed', () => {
  assert.throws(() => trainingMap([...primary.slice(1), extra.id], expanded), /print order/)
  assert.throws(() => trainingMap(primary, { ...cards, hedge_fund: { ...cards.hedge_fund, side: 'runner' } }),
    /Changed or missing design/)
  assert.throws(() => trainingMap(primary, { ...expanded, [extra.id]: { ...extra, formats: ['standard'] } }),
    /Unregistered/)
})

test('A hidden face may have no print, but a visible unknown print must never encode as zero', () => {
  const game = new Match('catalog', deck, decks['starter-runner'])
  const v = game.project(game.actingSeat)
  const map = trainingMap(primary, expanded)
  checkVisible(v, map)
  const back = { ...v.runner.identity, id: undefined }
  checkVisible({ ...v, focus: back }, map)
  assert.throws(() => checkVisible({ ...v, focus: { ...back, hosted: [{ ...back, seenId: extra.id }] } }, map),
    /Unregistered/)
  assert.throws(() => checkVisible({ ...v, actions: [{ ...v.actions[0], id: extra.id }] }, map), /Unregistered/)
  assert.throws(() => checkVisible({ ...v, decklist: { [extra.id]: 1 } }, map), /Unregistered/)
})

test('An independent tape matches the sealed TypeScript worker digest and terminal receipt', () => {
  const pair: [Deck, Deck] = [deck, decks['starter-runner']]
  const seed = 'catalog-worker', deal = 1
  const tape = currentTape(Match, pair, seed + '/' + deal, trainingMap(primary, expanded), deal)
  const verify = auditor({ seed, games: 2, pairs: [pair], forced_passes: true, live_ice: true, subroutines: true,
    captions: true, run_history: true, access_links: true, current_links: true })
  assert.ok(tape.checked.passes > 0 && tape.choices.length > 0)
  assert.deepEqual(verify({ deal, choices: tape.choices, complete: true }), tape.checked)
  const map = trainingMap(primary, expanded)
  const replay = (picks: number[]) => currentTape(Match, pair, seed + '/' + deal, map, deal, picks)
  assert.deepEqual(replay(tape.choices), tape)
  assert.throws(() => replay(tape.choices.slice(0, -1)), /Invalid replay choice/)
  assert.throws(() => replay([...tape.choices, 0]), /Surplus replay choices/)
  assert.throws(() => replay([-1]), /Invalid replay choice/)
})
