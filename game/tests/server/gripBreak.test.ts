import assert from 'node:assert/strict'
import test from 'node:test'
import { playedMove, type PlaybackMove } from '../../engine/playbackMove.ts'
import { gripBreakMoves } from '../../gripBreak.ts'
import { add, fixture, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

function encounter(ice = 'pharos', virus = 1) {
  const game = fixture()
  game.active = 'runner'
  const target = live(game, ice, 'hq')
  const breaker = install(game, 'audrey_v2')
  breaker.counters.virus = virus
  const cards = [add(game, 'sure_gamble').uid, add(game, 'sure_gamble').uid]
  start(game)
  const view = () => game.project('runner')
  game.apply('runner', view().actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const pump = view().actions.find(a => a.card === breaker.uid && a.dynamic === 'pump')!
  const plan = { ice: target.uid, subs: [0, 2], cards }
  return { game, breaker, pump, plan }
}

test('A grip break validates all targets first and records each explicit copy and counter payment in order', () => {
  const { game, breaker, pump, plan } = encounter()
  assert.equal(pump.gripBreak?.cards, 2)
  assert.equal(pump.gripBreak.max, 2)
  assert.equal(pump.breakQuote, undefined)
  const [a, b] = plan.cards
  for (const change of [{ ice: breaker.uid }, { subs: [0, 1, 2] }, { subs: [2, 0] },
    { cards: [a] }, { cards: [a, a] }, { cards: [a, breaker.uid] }]) {
    assert.throws(() => gripBreakMoves(game, pump.key, { ...plan, ...change }).next())
  }
  const facts: PlaybackMove[] = []
  for (const step of gripBreakMoves(game, pump.key, plan)) {
    facts.push(playedMove(game.project('runner'), step.key, step.plan))
    game.apply('runner', step.key, step.plan)
  }
  assert.deepEqual(facts.map(m => m.kind), ['ability', 'select', 'ability', 'select', 'break'])
  assert.deepEqual(facts.flatMap(m => m.kind === 'select' ? m.targets.map(f => 'uid' in f && f.uid) : []), [a, b])
  const last = facts.at(-1)!
  assert(last.kind === 'break')
  assert.deepEqual(last.breakCounter, { type: 'virus', count: 1 })
  assert.deepEqual(game.run!.subs.map(s => !!s.broken), [true, false, true])
  assert.equal(breaker.counters.virus, 0)
})

test('A grip payment finishes its selective break on ice encountered during access', () => {
  const game = fixture(true)
  game.active = 'runner'
  start(game)
  const breaker = install(game, 'audrey_v2')
  breaker.counters.virus = 1
  const hidden = add(game, 'herald', 'deck')
  game.apply('runner', game.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  step(game, 'continue')
  const view = game.project('runner')
  const pump = view.actions.find(a => a.gripBreak)!
  const card = view.runner.hand[0].uid
  const plan = { ice: view.run!.ice, subs: [1], cards: [card] }
  assert.notEqual(plan.ice, hidden.uid)
  for (const move of gripBreakMoves(game, pump.key, plan))
    game.apply('runner', move.key, move.plan)
  assert.ok(game.runner.discard.some(f => f.uid === card))
  assert.equal(breaker.counters.virus, 0)
  assert.deepEqual(game.run!.subs.map(s => !!s.broken), [false, true])
})

test('A grip pump stays available when ice restrictions or missing counters prevent the shortcut', () => {
  assert.equal(encounter('pharos', 0).pump.gripBreak, undefined)
  assert.equal(encounter('semak_samun').pump.gripBreak, undefined)
})

test('A Corp hold interrupts a direct response without retaining the grip payment', () => {
  const game = fixture()
  install(game, 'audrey_v2')
  const card = add(game, 'strike_fund')
  start(game)
  const response = game.project('runner').responses!.find(a => a.gripPump)!
  game.applyTiming({ side: 'corp', settings: { holding: true } })
  for (const step of gripBreakMoves(game, response.key, { cards: [card.uid], subs: [] }))
    game.apply('runner', step.key, step.plan)
  const priority = game.project('corp')
  assert.equal(priority.decision, 'corp')
  assert(!JSON.stringify(priority).includes(card.uid))
  game.apply('corp', priority.actions.find(a => a.kind === 'continue')!.key)
  assert(game.runner.hand.includes(card))
  assert(game.project('runner').actions.some(a => a.pickPurpose === 'trash' && a.card === card.uid))
})

test('A full grip break pays one virus counter per pair, including the last odd row', () => {
  const { game, breaker, pump, plan } = encounter('pharos', 2)
  const attack = game.run!
  const credits = game.runner.credits
  for (const step of gripBreakMoves(game, pump.key, { ...plan, subs: [0, 1, 2] }))
    game.apply('runner', step.key, step.plan)
  assert.deepEqual(attack.subs.map(s => s.broken), [true, true, true])
  assert.equal(breaker.counters.virus, 0)
  assert.equal(game.runner.credits, credits)
})
