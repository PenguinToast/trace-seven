import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { decks } from '../../catalog.ts'
import { winGoal } from '../../engine/playerStats.ts'
import { canRez } from '../../engine/rez.ts'
import { expose } from '../../engine/cards/shared/expose.ts'
import { add, exercise, fixture, identity, install, live, pass, pick, run, use } from '../rulings/corpRulingsHelpers.ts'

test('Harmony lowers both targets, and trashing Hiro during access returns hand capacity and scores two', () => {
  const g = fixture()
  identity(g, 'harmony_medtech_biomedical_pioneer')
  const h = live(g, 'chairman_hiro')
  live(g, 'mental_health_clinic')
  assert.equal(winGoal(g, 'runner'), g.goal - 1)
  assert.equal(winGoal(g, 'corp'), g.goal - 1)
  assert.equal(g.handSize('runner'), 4)
  g.runner.credits = 6
  exercise(g.access(h), d => pick(d, /Trash/))
  assert.equal(g.runner.points, 2)
  assert.equal(g.handSize('runner'), 6)
})

test('A successful run stops Tennin, and NeoTokyo pays once for its own root', () => {
  const corp = decks['starter-corp']
  const g = new Match('tennin', { ...corp, cards: { ...corp.cards, neotokyo_grid: 1 } }, decks['starter-runner'])
  identity(g, 'tennin_institute_the_secrets_within')
  const grid = live(g, 'neotokyo_grid')
  const agenda = install(g, 'hostile_takeover', grid.server)
  const start = g.corp.credits
  g.flags.lastSuccess = 1
  exercise(g.emit('turnStart'))
  assert.equal(agenda.counters.advancement, undefined)
  g.flags.lastSuccess = 0
  exercise(g.emit('turnStart'), d => pick(d, agenda))
  assert.equal(agenda.counters.advancement, 1)
  g.placeAdvancement(grid, 1, agenda)
  assert.equal(g.corp.credits, start + 1)
})

test('Psychic Field triggers on exposure and Nisei gains even when the bids match', () => {
  const g = fixture()
  identity(g, 'nisei_division_the_next_generation')
  const field = install(g, 'psychic_field', 'new')
  const start = g.corp.credits
  exercise(expose(g, g.runner.identity, field))
  assert.equal(g.corp.credits, start + 1)
  exercise(g.access(field), d => d.psiBid && d.side === 'corp' ? 1 : pass(d))
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.corp.credits, start + 1)
})

test('Shi.Kyū does nothing in R&D and offers a negative point instead of damage elsewhere', () => {
  const g = fixture()
  const kyu = add(g, 'shi_kyu', 'deck')
  exercise(g.access(kyu), pass)
  assert.equal(g.corp.credits, 5)
  g.move(kyu, 'discard')
  exercise(g.access(kyu), d => pick(d, '3', /−1 agenda point/))
  assert.equal(g.corp.credits, 2)
  assert.equal(g.runner.points, -1)
})

test('Mushin locks its fresh remote through the Runner turn, but Plan B can still score from HQ', () => {
  const g = fixture()
  const plan = add(g, 'plan_b')
  const target = add(g, 'hostile_takeover', 'deck')
  g.corp.clicks = 3
  exercise(g.play(add(g, 'fast_track')), d => pick(d, target))
  exercise(g.play(add(g, 'mushin_no_shin')), d => pick(d, plan))
  assert.equal(plan.counters.advancement, 3)
  assert.ok(!canRez(g, plan, Infinity))
  g.serial++
  assert.ok(!canRez(g, plan, Infinity))
  exercise(g.access(plan), d => d.side === 'corp' ? pick(d, target) : pass(d))
  assert.equal(g.corp.points, 1)
  g.serial++
  assert.ok(canRez(g, plan, Infinity))
})

test('Tori replaces an entire first net hit with one core damage, leaving later net hits unchanged', () => {
  const corp = decks['starter-corp']
  const g = new Match('tori', { ...corp, cards: { ...corp.cards, tori_hanzo: 1 } }, decks['starter-runner'])
  const tori = live(g, 'tori_hanzo', 'rd')
  run(g)
  exercise(g.damage(3, 'net', tori), d => pick(d, 'Yes'))
  assert.equal(g.runner.core, 1)
  assert.equal(g.runner.hand.length, 4)
  exercise(g.damage(2, 'net', tori))
  assert.equal(g.runner.hand.length, 2)
  assert.equal(g.corp.credits, 3)
})

test('Tenma swaps ice across servers and Diversified Portfolio counts occupied roots only', () => {
  const g = fixture()
  const line = live(g, 'tenma_line')
  const a = install(g, 'ice_wall', 'rd')
  const b = install(g, 'ice_wall', 'new')
  const spare = install(g, 'enigma', 'hq')
  g.corp.clicks = 1
  const remote = b.server
  use(g, line, d => pick(d, a, b))
  assert.equal(b.server, 'rd')
  assert.equal(a.server, remote)
  assert.equal(spare.server, 'hq')
  const start = g.corp.credits
  exercise(g.play(add(g, 'diversified_portfolio')))
  assert.equal(g.corp.credits, start)
})

test('Cerebral Cast lets the Runner choose a tag after a successful run and different bids', () => {
  const g = fixture()
  const op = add(g, 'cerebral_cast')
  assert.ok(!g.canPlay(op))
  exercise(g.play(add(g, 'medical_research_fundraiser')))
  assert.equal(g.runner.credits, 8)
  g.flags.lastSuccess = 1
  exercise(g.play(op), d => d.psiBid && d.side === 'corp' ? 1 : pick(d, /Take 1 tag/))
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.core, 0)
})
