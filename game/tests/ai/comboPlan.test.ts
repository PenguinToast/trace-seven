import assert from 'node:assert/strict'
import test from 'node:test'
import type { Match } from '../../engine.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'
import { observeDecision } from '../../ai/memory.ts'
import { serverDefense } from '../../ai/corp/defense.ts'

function spend(g: Match) {
  g.active = 'corp'
  g.corp.clicks = 3
  play(g['actionPhase']('corp', g.corp), hardPilot(g, 'corp', { sure_gamble: 3 }))
}

test('Two Biotics score Efficiency Committee, then its click pays for Shipment after the final basic advance', () => {
  const g = fixture('cerebral_imaging_infinite_frontiers')
  const ec = add(g, 'efficiency_committee')
  add(g, 'biotic_labor')
  add(g, 'biotic_labor')
  spend(g)
  assert.ok(g.corp.scored.includes(ec))
  const pv = add(g, 'project_vitruvius')
  add(g, 'shipment_from_sansan')
  spend(g)
  assert.equal(ec.counters.agenda, 2)
  assert.ok(g.corp.scored.includes(pv))
})

test('Cerebral Imaging delays a fast score that would force a discard of its other agenda', () => {
  const g = fixture('cerebral_imaging_infinite_frontiers')
  g.corp.credits = 5
  const pv = add(g, 'project_vitruvius')
  add(g, 'efficiency_committee')
  add(g, 'biotic_labor')
  add(g, 'shipment_from_sansan')
  add(g, 'hedge_fund')
  spend(g)
  assert.ok(g.corp.hand.includes(pv))
  assert.ok(g.corp.credits >= 9)
  spend(g)
  assert.ok(g.corp.scored.includes(pv))
  assert.ok(g.corp.credits >= 4)
})

test('A tag stack offers little protection against a Runner who floats tags and no guaranteed toll', () => {
  const g = fixture()
  for (const id of ['data_raven', 'hunter', 'matrix_analyzer']) rez(g, id, 'hq')
  g.runner.tags = 3
  const guard = () => {
    const x = observeDecision(g.project('corp'), 'hard', {}, { sure_gamble: 3 })
    return serverDefense(x, x.server('hq')!, 20)
  }
  assert.equal(guard().toll, 0)
  assert.ok(guard().tax < 1.3)
  put(g, 'ice_wall', 'hq')
  assert.ok(guard().stop)
})

test('Couriers gathers seven advancements for Government Takeover after two protected advances', () => {
  const g = fixture('weyland_consortium_builder_of_nations')
  g.goal = 7
  const wall = rez(g, 'fire_wall', 'new')
  wall.counters.advancement = 4
  const source = rez(g, 'ice_wall', 'rd')
  source.counters.advancement = 3
  const gov = add(g, 'government_takeover')
  add(g, 'red_planet_couriers')
  spend(g)
  assert.equal(gov.server, wall.server)
  assert.equal(gov.counters.advancement, 2)
  spend(g)
  assert.ok(g.corp.scored.includes(gov))
  assert.equal((wall.counters.advancement ?? 0) + (source.counters.advancement ?? 0), 0)
})

test('A Titan Atlas counter finds the Biotic Labor for another fast Atlas score', () => {
  const g = fixture('titan_transnational_investing_in_your_future')
  const first = put(g, 'project_atlas', 'new')
  first.counters.advancement = 3
  g.active = 'corp'
  play(g.score(first))
  assert.equal(first.counters.agenda, 1)
  add(g, 'biotic_labor', 'deck')
  const second = add(g, 'project_atlas')
  spend(g)
  assert.ok(g.corp.scored.includes(second))
  assert.equal(second.counters.agenda, 1)
})

test('Relocation sets up Diagnostics to play three operations without exposing an agenda', () => {
  const g = fixture('cerebral_imaging_infinite_frontiers')
  const move = add(g, 'hasty_relocation')
  const combo = add(g, 'accelerated_diagnostics')
  add(g, 'global_food_initiative')
  spend(g)
  assert.ok(g.corp.discard.includes(move))
  assert.ok(g.corp.discard.includes(combo))
  assert.ok(g.corp.credits >= 41)
  assert.ok(g.corp.discard.every(t => t.card.type === 'operation'))
})

test('Weyland turns on Tyrant and funds a discount on a second ice with a single Shipment', () => {
  const g = fixture('weyland_consortium_because_we_built_it')
  const gate = put(g, 'tyrant', 'rd')
  const guard = () => {
    const x = observeDecision(g.project('corp'), 'hard', {}, { sure_gamble: 3 })
    return serverDefense(x, x.server('rd')!, 20)
  }
  assert.equal(guard().stop, false)
  gate.rezzed = true // Tyrant can only be advanced while rezzed.
  const belt = put(g, 'asteroid_belt', 'hq')
  const shipment = add(g, 'shipment_from_kaguya')
  g.corp.identity.counters.credit = 1
  spend(g)
  assert.ok(g.corp.discard.includes(shipment))
  assert.ok(gate.counters.advancement >= 1)
  assert.ok(belt.counters.advancement >= 2)
  assert.equal(g.corp.identity.counters.credit, 0)
  assert.equal(guard().stop, true)
})

test('Reclamation Order names Biotic and retrieves both copies without toggling one back off', () => {
  const g = fixture('cerebral_imaging_infinite_frontiers')
  const copies = [add(g, 'biotic_labor', 'discard'), add(g, 'biotic_labor', 'discard')]
  add(g, 'efficiency_committee')
  add(g, 'reclamation_order')
  spend(g)
  assert.ok(copies.every(t => g.corp.hand.includes(t)))
  spend(g)
  assert.equal(g.corp.scored[0].id, 'efficiency_committee')
})

test('Shutdown and Jackson stack three Shipments for a winning Diagnostics, but never mill for too few', () => {
  for (const copies of [3, 2]) {
    const g = fixture('cerebral_imaging_infinite_frontiers')
    g.goal = 7
    g.corp.extraPoints = 4
    g.corp.points = 4
    g.flags.lastRuns = 1
    g['lists'].corp = {
      shipment_from_sansan: copies, jackson_howard: 1, accelerated_diagnostics: 1, power_shutdown: 1,
    }
    const agenda = add(g, 'priority_requisition')
    add(g, 'power_shutdown')
    add(g, 'accelerated_diagnostics')
    rez(g, 'jackson_howard', 'new')
    add(g, 'shipment_from_sansan', 'discard')
    for (let i = 1; i < copies; i++) add(g, 'shipment_from_sansan', 'deck')
    if (copies === 3) {
      assert.throws(() => spend(g), () => g.winner === 'corp')
      assert.ok(g.corp.scored.includes(agenda))
    } else {
      spend(g)
      assert.ok(g.corp.deck.length > 0)
    }
  }
})
