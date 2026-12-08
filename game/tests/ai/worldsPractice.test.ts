import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { responseRisk } from '../../ai/runner/targets.ts'
import type { Decision } from '../../engine/api.ts'
import { registry } from '../../registry.ts'
import { add, fixture, next, play, put } from '../rulings/rigCases.ts'

type Game = ReturnType<typeof fixture>
const kill = { public_trail: 1, end_of_the_line: 1, hedge_fund: 3 }
const magdalene = 'magdalene_keino_chemutai_cryptarchitect'

function pilot(g: Game, side: 'runner' | 'corp', opponent: Record<string, number>, own?: Record<string, number>) {
  return (d: Decision) => {
    if (d.side !== side) return next(d)
    const previous = g['current']
    g['current'] = d
    const view = g.project(d.side)
    g['current'] = previous
    if (own) view.decklist = own
    return view.actions.indexOf(decide(view, 'hard', {}, opponent).action)
  }
}

function action(g: Game) {
  const side = 'runner'
  const options = [...g['basics'](side), ...g['paid'](side, 'action', false, false)]
  g['current'] = { side, phase: 'action', options }
  return decide(g.project(side), 'hard', {}, kill).action
}

test('Ritual earns an opening click while a late copy waits for next turn', () => {
  const g = fixture(undefined, magdalene)
  const ritual = add(g, 'ritual')
  assert.equal(action(g).card, ritual.uid)
  g.runner.clicks = 2
  assert.notEqual(action(g).card, ritual.uid)
  g.runner.clicks = 4
  g.runner.deck.length = 1
  assert.notEqual(action(g).card, ritual.uid)
})

test('Use the installed credit counters before paying for a second copy', () => {
  const g = fixture()
  const live = put(g, 'coalescence')
  const spare = add(g, 'coalescence')
  g.runner.credits = 2
  assert.equal(action(g).card, live.uid)
  live.counters.power = 0
  assert.equal(action(g).card, spare.uid)
  put(g, 'conduit')
  put(g, 'unity')
  assert.notEqual(action(g).card, spare.uid)
})

test('Magdalene can install a missing breaker at discard, but must be able to pay for it', () => {
  for (const credits of [1, 2]) {
    const g = fixture(undefined, magdalene)
    const gauss = add(g, 'gauss')
    for (let i = 0; i < 5; i++) add(g, 'pinhole_threading')
    g.runner.clicks = 0
    g.runner.credits = credits
    play(g['discardPhase']('runner'), pilot(g, 'runner', { hedge_fund: 3 }))
    assert.equal(gauss.zone, credits === 2 ? 'installed' : 'hand')
    assert.equal(g.runner.credits, credits === 2 ? 0 : credits)
  }
})

test('The Runner reserves a Public Trail escape only for a live, affordable follow-up', () => {
  const g = fixture()
  add(g, 'hedge_fund')
  const risk = (hand = 3, money = 7, list: Record<string, number> = kill) =>
    responseRisk(context(g.project('runner'), 'hard', {}, list), hand, money)
  g.corp.credits = 5
  assert.equal(risk(), false)
  g.corp.credits = 6
  assert.equal(risk(), true)
  assert.equal(risk(4), false)
  assert.equal(risk(3, 8), false)
  assert.equal(risk(3, 7, { public_trail: 2 }), false)
  assert.equal(risk(3, 7, { end_of_the_line: 2 }), false)
  const spent = add(g, 'end_of_the_line', 'discard')
  spent.faceup = true
  assert.equal(risk(), false)
})

test('Pay the last eight credits to avoid a lethal tag while the Corp can still act', () => {
  for (const clicks of [0, 2]) {
    const g = fixture()
    g.active = 'corp'
    g.runner.credits = 8
    g.runner.clicks = 0
    g.corp.clicks = clicks
    g.corp.credits = 3
    add(g, 'end_of_the_line')
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    const trail = add(g, 'public_trail', 'discard')
    trail.faceup = true
    play(registry[trail.id].play!(g, trail), pilot(g, 'runner', kill))
    assert.equal(g.runner.tags, clicks ? 0 : 1)
    assert.equal(g.runner.credits, clicks ? 0 : 8)
  }
})

test('Precision Design recovers the missing ice, then keeps its scoring operation through discard', () => {
  const g = fixture('haas_bioroid_precision_design')
  const own = { flood_the_market: 3, spin_doctor: 3, palisade: 3, send_a_message: 3, hedge_fund: 3 }
  const choose = pilot(g, 'corp', { sure_gamble: 3 }, own)
  g.active = 'corp'
  const agenda = put(g, 'project_ingatan', 'new')
  agenda.counters.advancement = 3
  const ice = add(g, 'palisade', 'discard')
  const tool = add(g, 'flood_the_market', 'discard')
  g.corp.clicks = 0
  play(g.score(agenda), choose)
  assert.equal(ice.zone, 'hand')
  g.move(tool, 'hand')
  const limit = g.handSize('corp')
  for (let i = 2; i <= limit; i++) add(g, 'hedge_fund')
  play(g['discardPhase']('corp'), choose)
  assert.equal(tool.zone, 'hand')
  assert.equal(g.corp.hand.length, limit)
})

test('A tag can remove the repeatable Archives route to an agenda in R&D', () => {
  const g = fixture()
  put(g, 'telework_contract')
  const eru = put(g, 'eru_ayase_pessoa')
  add(g, 'send_a_message', 'deck')
  g.active = 'corp'
  g.runner.tags = 1
  g.corp.credits = 4
  g.corp.clicks = 1
  g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
  const v = g.project('corp')
  v.decklist = { send_a_message: 1, hedge_fund: 8 }
  const move = () => decide(v, 'hard', {}, { telework_contract: 1, eru_ayase_pessoa: 1 }).action
  const chosen = move()
  assert.equal(chosen.kind, 'trash-resource')
  assert.equal(chosen.card, eru.uid)
  v.decklist = { hedge_fund: 9 }
  assert.notEqual(move().card, eru.uid)
})

test('Keep a future central payoff when forced to choose between it and replaceable income', () => {
  const g = fixture()
  g.runner.clicks = 0
  const dive = add(g, 'deep_dive')
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  play(g['discardPhase']('runner'), pilot(g, 'runner', { hedge_fund: 3 }))
  assert.equal(dive.zone, 'hand')
  assert.equal(g.runner.hand.length, 5)
})
