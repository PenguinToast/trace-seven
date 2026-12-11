import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import { library } from '../../lists.ts'
import type { Action } from '../../types.ts'
import { add, fixture, next, play, put } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function network(credits: number) {
  const g = fixture('haas_bioroid_precision_design')
  g.goal = 7
  g.active = 'corp'
  g.corp.credits = credits
  g.corp.clicks = 3
  const rooms = ['drafter', 'drafter', 'drafter', 'ablative_barrier', 'ablative_barrier']
    .map(id => put(g, id, 'new').server!)
  const turn = () => {
    const memory = {}, actions: Action[] = []
    play(g['actionPhase']('corp', g.corp), d => {
      if (d.side !== 'corp') return next(d)
      const v = decisionView(g, d)
      v.decklist = library.nrdb99046.cards
      const a = decide(v, 'hard', memory, library['worlds26-03-runner'].cards).action
      actions.push(a)
      return v.actions.indexOf(a)
    })
    return actions
  }
  return { g, rooms, turn }
}

test('Use the score click and free install to play the recovered double twice when funded', () => {
  for (const credits of [10, 9]) {
    const { g, rooms, turn } = network(credits)
    put(g, 'the_powers_that_be', rooms[0])
    put(g, 'synchrocyclotron', rooms[1])
    put(g, 'wage_workers', rooms[2])
    put(g, 'tiered_subscription', rooms[3])
    add(g, 'melies_city_luxury_line')
    add(g, 'send_a_message')
    const flood = add(g, 'flood_the_market')
    add(g, 'fully_operational', 'discard')
    const actions = turn()
    assert.equal(g.corp.scored[0].id, 'melies_city_luxury_line')
    assert.equal(actions.filter(a => a.kind === 'play' && a.id === flood.id).length, credits === 10 ? 2 : 1)
    assert.equal(g.corp.points, credits === 10 ? 6 : 3)
  }
})

test('Humanoid Resources can fill its own vacant server and play a double only with the discount', () => {
  for (const active of [true, false]) {
    const { g, rooms, turn } = network(1)
    const machine = put(g, 'synchrocyclotron', rooms[0])
    if (active) play(g.rez(machine, Infinity))
    put(g, 'wage_workers', rooms[1])
    put(g, 'tiered_subscription', rooms[2])
    put(g, 'tiered_subscription', rooms[3])
    put(g, 'humanoid_resources', rooms[4])
    const agenda = add(g, 'send_a_message', 'deck')
    add(g, 'flood_the_market')
    turn()
    assert.equal(agenda.zone, active ? 'scored' : 'hand')
    assert.equal(machine.zone, 'installed')
  }
})

test('Refill protected remotes before Fully Operational if the third install refunds a usable click', () => {
  for (const credits of [3, 2]) {
    const { g, rooms, turn } = network(credits)
    const workers = put(g, 'wage_workers', rooms[0])
    put(g, 'tiered_subscription', rooms[1])
    add(g, 'the_powers_that_be')
    add(g, 'synchrocyclotron')
    const spare = add(g, 'wage_workers')
    add(g, 'fully_operational')
    const actions = turn()
    assert.equal(workers.rezzed, credits === 3)
    assert.equal(spare.zone, credits === 3 ? 'installed' : 'hand')
    assert.equal(actions.filter(a => a.mode === 'gain-2-credits' || a.mode === 'draw-2-cards').length,
      credits === 3 ? 6 : 5)
  }
})

test('A funded Fully Operational digs over the HQ limit for a missing agenda, then stops drawing', () => {
  const { g, rooms, turn } = network(11)
  put(g, 'synchrocyclotron', rooms[0])
  put(g, 'tiered_subscription', rooms[1])
  put(g, 'tiered_subscription', rooms[2])
  put(g, 'wage_workers', rooms[3])
  for (const id of ['fully_operational', 'flood_the_market', 'predictive_planogram',
    'predictive_planogram', 'top_down_solutions', 'top_down_solutions']) add(g, id)
  const agenda = add(g, 'send_a_message', 'deck')
  const actions = turn()
  assert.equal(actions[0].id, 'fully_operational')
  assert.equal(actions.filter(a => a.mode === 'draw-2-cards').length, 1)
  assert.equal(agenda.zone, 'scored')
})
