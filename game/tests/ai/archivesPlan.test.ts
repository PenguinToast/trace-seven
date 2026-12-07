import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import type { Match } from '../../engine.ts'
import { add, fixture, next, play, put, rez, use, type Answer } from '../rulings/rigCases.ts'

function pilot(g: Match): Answer {
  const memory: Memory = {}
  return d => {
    if (d.side !== 'corp') return next(d)
    const previous = g['current']
    g['current'] = d
    const v = g.project('corp')
    g['current'] = previous
    const key = choose(v, 'hard', memory, { sure_gamble: 3 })
    return v.actions.findIndex(a => a.key === key)
  }
}

test('AU Co. saves its filter with a full HQ or a short R&D, but can still refill a depleted HQ', () => {
  function draw(hand: number, deck: number) {
    const g = fixture('au_co_the_gold_standard_in_clones')
    g.active = 'corp'
    g.corp.identity.counters.power = 2
    for (let i = 0; i < hand; i++) add(g, 'hedge_fund')
    while (g.corp.deck.length < deck) add(g, 'hedge_fund', 'deck')
    g.corp.deck.length = deck
    play(g['beginTurn']('corp', g.corp), pilot(g))
    return g.corp.hand.length - hand
  }
  assert.equal(draw(5, 16), 1)
  assert.equal(draw(3, 16), 3)
  assert.equal(draw(3, 8), 1)
  assert.equal(draw(2, 8), 3)
  assert.equal(draw(0, 4), 1)
})

test('Successive Cohort payouts leave room for compulsory draws', () => {
  const g = fixture()
  g.active = 'corp'
  rez(g, 'cohort_guidance_program', 'new')
  rez(g, 'cohort_guidance_program', 'new')
  add(g, 'hedge_fund')
  g.corp.deck.length = 3
  const credits = g.corp.credits
  play(g['beginTurn']('corp', g.corp), pilot(g))
  assert.equal(g.corp.credits, credits + 2)
  assert.equal(g.corp.deck.length, 1)
})

test('Cohort can advance without revealing the agenda reserved for recycling', () => {
  const g = fixture()
  g.active = 'corp'
  const target = put(g, 'see_how_they_run', 'new')
  rez(g, 'cohort_guidance_program', 'new')
  const spare = add(g, 'hedge_fund', 'discard')
  const agenda = add(g, 'false_lead', 'discard')
  play(g['beginTurn']('corp', g.corp), pilot(g))
  assert.equal(target.counters.advancement, 1)
  assert.equal(spare.faceup, true)
  assert.equal(agenda.faceup, false)
})

test('Cohort keeps both halves of a finish that needs the last tag and one basic credit', () => {
  const g = fixture()
  g.active = 'corp'
  rez(g, 'cohort_guidance_program', 'new')
  g.corp.credits = 4
  g.runner.tags = 1
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  const first = add(g, 'mindscaping')
  const second = add(g, 'end_of_the_line')
  play(g['beginTurn']('corp', g.corp), pilot(g))
  assert.equal(first.zone, 'hand')
  assert.equal(second.zone, 'hand')
})

test('Moon Pool fills both advancement slots without stranding an extra agenda in Archives', () => {
  for (const waiting of [0, 1, 2]) {
    const g = fixture()
    g.active = 'corp'
    const target = put(g, 'see_how_they_run', 'new')
    const pool = rez(g, 'moon_pool', 'new')
    add(g, 'false_lead')
    add(g, 'fujii_asset_retrieval')
    add(g, 'false_lead', 'discard').faceup = true
    for (let i = 0; i < waiting; i++) add(g, 'fujii_asset_retrieval', 'discard')
    use(g, pool, 'action', pilot(g))
    assert.equal(target.counters.advancement, 2)
    assert.equal(g.corp.hand.length, waiting)
    assert.equal(g.corp.discard.length, 1)
  }
})
