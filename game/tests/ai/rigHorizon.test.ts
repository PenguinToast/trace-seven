import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { observeDecision } from '../../ai/memory.ts'
import { remainingDeck } from '../../ai/remaining.ts'
import { rank } from '../../ai/policy.ts'
import { add, fixture, play, put } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

function guarded(tutor: boolean, hidden = 'ice_wall') {
  const g = fixture()
  put(g, hidden, 'rd')
  put(g, 'enigma', 'hq')
  g.corp.credits = 7
  g.runner.clicks = 1
  g.runner.credits = tutor ? 7 : 4
  g.runner.deck.length = 0
  const decklist: Record<string, number> = {}
  for (const id of ['corroder', 'gordian_blade', 'magnum_opus', 'sure_gamble']) {
    add(g, id, 'deck')
    decklist[id] = 1
  }
  for (const id of ['femme_fatale', 'femme_fatale', ...(tutor ? ['special_order'] : [])]) {
    add(g, id)
    decklist[id] = (decklist[id] ?? 0) + 1
  }
  const pick = (walls: number, gates: number, search = false) => {
    const options = g['clickActions']('runner')
    const v = decisionView(g, { side: 'runner', phase: 'action', options })
    v.decklist = decklist
    const list = { ice_wall: walls, enigma: gates, project_beale: 3 }
    if (!search) return rank(context(v, 'hard', {}, list))!
    const memory: Memory = {}
    const selected = decide(v, 'hard', memory, list)
    play(options[v.actions.indexOf(selected.action)].exec!(), hardPilot(g, 'runner', list, memory))
    return selected
  }
  return { g, pick }
}

test('On the last click the registered mix changes the tutor target, hidden positions and stack order do not', () => {
  for (const hidden of ['ice_wall', 'enigma']) {
    const { g, pick } = guarded(true, hidden)
    const wall = pick(3, 1)
    assert.equal(wall.tutor, 'corroder')
    assert.equal(wall.coverage?.turn, 1)
    g.runner.deck.reverse()
    assert.deepEqual(pick(3, 1), wall)
    const gate = pick(1, 3, true)
    assert.equal(gate.tutor, 'gordian_blade')
    assert.ok(g.runner.hand.some(f => f.id === gate.tutor))
    assert.ok(!g.runner.hand.some(f => f.id === wall.tutor))
  }
})

test('A dig budgets clicks for installation and the break across two turn boundaries', () => {
  const { g, pick } = guarded(false)
  const first = pick(1, 3)
  assert.equal(first.action.kind, 'draw')
  assert.equal(first.prize, undefined)
  assert.equal(first.coverage?.turn, 2)
  assert.equal(first.coverage?.tools[0], 'gordian_blade')
  assert.ok(first.coverage.bank >= 6)
  g.runner.deck.reverse()
  assert.deepEqual(pick(1, 3), first)
  // Removing all affordable targets removes the proposed dig.
  assert.equal(pick(0, 0).coverage, undefined)
})

test('Opening extras and registered copies survive a change of zone in the stack estimate', () => {
  for (const identity of ['adam_compulsive_hacker', 'reboot_adam_compulsive_hacker']) {
    const g = fixture(undefined, identity)
    const extras = ['always_be_running', 'safety_first', 'neutralize_all_threats']
    for (const id of extras) g.startWithCard(id, 'runner')
    add(g, 'always_be_running', 'deck')
    const memory: Memory = {}
    const read = () => {
      const view = g.project('runner')
      view.decklist = { always_be_running: 1, sure_gamble: 8 }
      const x = observeDecision(view, 'hard', memory, { ice_wall: 3 })
      assert.equal(view.decklist.always_be_running, 1)
      return remainingDeck(x.v)
    }
    assert.equal(read()?.always_be_running, 1)
    const directive = g.rig.find(f => f.id === 'always_be_running')!
    g.turn++
    play(g.trash(directive))
    assert.equal(read()?.always_be_running, 1)
    // The registered copy is now in grip as well as the generated
    // copy in the heap. Neither remains an out in the stack.
    play(g.draw('runner', 1))
    assert.equal(read()?.always_be_running, 0)
  }
})
