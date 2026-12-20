import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

test('Install on the guard before it gains a virus counter. Drawing the same card cannot remove the ice next turn', () => {
  function choose(held: boolean, layered: boolean) {
    const g = fixture('weyland_consortium_building_a_better_world', 'gabriel_santiago_consummate_professional')
    const wall = rez(g, 'ice_wall', 'new')
    if (layered) rez(g, 'enigma', wall.server!)
    rez(g, 'architect', 'hq')
    rez(g, 'architect', 'rd')
    put(g, 'gordian_blade')
    g.runner.deck.length = 0
    add(g, 'parasite', held ? 'hand' : 'deck')
    add(g, 'surfer', 'deck')
    for (let i = 0; i < 3; i++) add(g, 'surfer')
    g.runner.clicks = 1
    g.runner.credits = 10
    g.check()
    const v = decisionView(g, { side: 'runner', phase: 'action', options: g['clickActions']('runner') })
    v.decklist = { surfer: 4, parasite: 1, gordian_blade: 1 }
    const pick = rank(context(v, 'hard', {}, { ice_wall: 1, enigma: 1, architect: 2, project_atlas: 3 }))!
    return { pick, wall }
  }
  for (const layered of [true, false]) {
    const { pick, wall } = choose(true, layered)
    assert.equal(pick.action.id, 'parasite')
    assert.equal(pick.installChoice?.card, wall.uid)
    assert.equal(pick.coverage?.turn, 1)
    assert.equal(pick.coverage?.reach, 1)
    assert.notEqual(choose(false, layered).pick.coverage?.turn, 1)
  }
})

test('Atman must match the ice after the install bonus expires', () => {
  const g = fixture('weyland_consortium_building_a_better_world', 'gabriel_santiago_consummate_professional')
  rez(g, 'ice_wall', 'new')
  rez(g, 'enigma', 'hq')
  rez(g, 'enigma', 'rd')
  put(g, 'llds_processor')
  add(g, 'atman')
  for (let i = 0; i < 3; i++) add(g, 'surfer')
  g.runner.clicks = 1
  g.runner.credits = 7
  g.check()
  const v = decisionView(g, { side: 'runner', phase: 'action', options: g['clickActions']('runner') })
  const pick = rank(context(v, 'hard', {}, { ice_wall: 1, enigma: 2, project_atlas: 3 }))!
  assert.equal(pick.action.id, 'atman')
  assert.equal(pick.coverage?.turn, 1)
  assert.equal(pick.installChoice?.power, 1)
})
