import assert from 'node:assert/strict'
import test from 'node:test'
import { cardAbilities } from '../../engine/actions.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { start } from '../rulings/corpRulingsHelpers.ts'
import { decide } from '../../ai.ts'
import { hardPilot } from './pilot.ts'

function lateTurn(deck: number) {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.deck.length = deck
  const pilot = hardPilot(g, 'corp', { sure_gamble: 3 })
  const pick = () => {
    const options = [...g['basics']('corp'), ...cardAbilities(g, 'corp', { phase: 'action', rez: true, score: true })]
    return options[pilot({ side: 'corp', phase: 'action', options })]
  }
  return { g, pilot, pick }
}

test('A draw-two operation must leave time to score, including when offered as a free play', () => {
  const { g, pilot, pick } = lateTurn(3)
  const install = add(g, 'top_down_solutions')
  assert.equal(pick().card, install.uid)
  // Sudden Commandment draws two before offering the second operation.
  play(g.play(add(g, 'sudden_commandment')), pilot)
  assert.equal(install.zone, 'hand')
  assert.equal(g.corp.deck.length, 1)
  assert.notEqual(pick().card, install.uid)
})

test('A winning Midnight-3 Arcology scores before the draw, an earlier one needs three cards', () => {
  const { g, pilot, pick } = lateTurn(2)
  const target = put(g, 'midnight_3_arcology', 'new')
  target.counters.advancement = 4
  assert.notEqual(pick().kind, 'score')
  g.addToScore(add(g, 'offworld_office'))
  g.addToScore(add(g, 'offworld_office'))
  g.check()
  assert.equal(pick().kind, 'score')
  assert.throws(() => play(g.score(target), pilot), () => g.winner === 'corp')
})

test('Score a second agenda in time to win, including when it makes a ready Midnight-3 safe', () => {
  for (const pair of [false, true]) {
    const g = fixture('haas_bioroid_precision_design')
    g.active = 'corp'
    const first = put(g, 'midnight_3_arcology', 'new')
    if (pair) first.counters.advancement = 4
    // Saving to rez this ice must not veto an advance elsewhere.
    put(g, 'bran_1_0', first.server)
    const second = add(g, 'elivagar_bifurcation')
    g.corp.credits = 2
    g.corp.extraPoints = g.goal - (pair ? 3 : 1)
    g.corp.deck.length = 2
    start(g)
    const memory = {}
    for (let i = 0; i < 10 && !g.winner; i++) {
      assert.equal(g.actingSeat, 'corp')
      const { action } = decide(g.project('corp'), 'hard', memory, { sure_gamble: 3 })
      g.apply('corp', action.key)
    }
    assert.equal(g.winner, 'corp')
    assert.ok(g.corp.scored.includes(second))
    assert.equal(g.corp.scored.includes(first), pair)
  }
})

test('Humanoid Resources leaves time for multiple scores when HQ already holds the points', () => {
  const { g, pick } = lateTurn(4)
  const asset = rez(g, 'humanoid_resources', 'new')
  for (let i = 0; i < 2; i++) add(g, 'send_a_message')
  assert.notEqual(pick().card, asset.uid)
  for (let i = 0; i < 4; i++) add(g, 'hedge_fund', 'deck')
  assert.equal(pick().card, asset.uid)
})

test('Mindscaping can damage a tagged Runner when the draw would lose before returning a card', () => {
  const { g, pilot, pick } = lateTurn(1)
  const card = add(g, 'mindscaping')
  assert.notEqual(pick().card, card.uid)
  g.runner.tags = 1
  for (let i = 0; i < 2; i++) add(g, 'sure_gamble')
  assert.equal(pick().card, card.uid)
  play(g.play(card), pilot)
  assert.equal(g.runner.hand.length, 1)
  assert.equal(g.corp.deck.length, 1)
})

test('Start the pair of three-point scores in time even when the Runner can contest either', () => {
  const g = fixture()
  g.active = 'corp'
  g.turn = 17
  g.corp.clicks = 3
  g.corp.extraPoints = g.goal - 6
  g.runner.extraPoints = g.goal - 1
  g.check()
  const remote = rez(g, 'palisade', 'new').server
  put(g, 'marjanah')
  add(g, 'superconducting_hub')
  add(g, 'melies_city_luxury_line')
  add(g, 'melies_city_luxury_line')
  const choose = (draws: number, credits = 15) => {
    g.corp.credits = credits
    g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
    const v = g.project('corp')
    v.corp.deck = draws
    return decide(v, 'hard', {}, { marjanah: 1, sure_gamble: 8 }).action
  }
  assert.notEqual(choose(5).server, remote)
  // Two advances now and three next turn. Keep waiting if one is unfunded.
  assert.notEqual(choose(4, 4).server, remote)
  assert.equal(choose(4).id, 'melies_city_luxury_line')
  assert.equal(choose(4).server, remote)
  // If a single score now wins, there's time to improve the remote.
  g.corp.extraPoints = g.goal - 3
  g.check()
  assert.notEqual(choose(4).server, remote)
})
