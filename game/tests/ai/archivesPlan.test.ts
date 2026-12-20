import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import type { Match } from '../../engine.ts'
import { fixture as match, start, step } from '../rulings/corpRulingsHelpers.ts'
import { add, fixture, play, put, rez, use } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

const pilot = (g: Match) => hardPilot(g, 'corp', { sure_gamble: 3 })

test('Keyhole puts an inspected agenda in Archives without revealing the other titles or copy IDs', () => {
  const g = match(true)
  g.active = 'runner'
  start(g)
  const keyhole = put(g, 'keyhole')
  add(g, 'hedge_fund', 'deck')
  const agenda = add(g, 'reboot_napd_contract', 'deck')
  const hidden = add(g, 'reboot_guard', 'deck')
  step(g, 'credit')
  step(g, 'ability', keyhole)
  step(g, 'continue')
  const v = g.project('runner')
  assert.deepEqual(v.actions.map(a => a.id).sort(), ['hedge_fund', hidden.id, agenda.id])
  assert.ok(v.actions.every(a => !a.card))
  assert.ok(g.menu().every(key => !key.includes(agenda.id)))
  for (const side of ['corp', 'spectator'] as const) {
    const other = g.project(side)
    assert.deepEqual(other.actions, [])
    assert.ok(!JSON.stringify(other).includes(hidden.id))
  }
  const pick = decide(v, 'hard', {}, { hedge_fund: 3, [agenda.id]: 1, [hidden.id]: 1 })
  g.apply('runner', pick.action.key)
  assert.ok(g.corp.discard.includes(agenda))
  assert.equal(agenda.faceup, true)
  assert.ok(g.corp.deck.includes(hidden))
  assert.ok(!JSON.stringify(g.project('spectator')).includes(hidden.id))
})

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
