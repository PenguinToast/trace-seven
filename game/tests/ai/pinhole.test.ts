import assert from 'node:assert/strict'
import test from 'node:test'
import type { Memory } from '../../ai.ts'
import { library } from '../../lists.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

const pd = library.nrdb99046
function action(g: ReturnType<typeof fixture>, pilot: ReturnType<typeof hardPilot>) {
  const options = g['basics']('runner')
  return options[pilot({ phase: 'action', side: 'runner', options })]
}

test('Thread through an empty central and host the protected Wage Workers for one credit', () => {
  const g = fixture(pd.identity, library['worlds26-03-runner'].identity)
  const decoy = rez(g, 'tiered_subscription', 'new')
  const wages = rez(g, 'wage_workers', 'new')
  for (const id of [decoy.server, wages.server, 'rd', 'archives']) rez(g, 'palisade', id)
  const cup = put(g, 'cupellation')
  add(g, 'deep_dive')
  add(g, 'pinhole_threading')
  g.runner.credits = 2
  const memory: Memory = {}
  const pilot = hardPilot(g, 'runner', pd.cards, memory)
  const move = action(g, pilot)
  assert.equal(move.id, 'pinhole_threading')
  play(move.exec!(), pilot)
  assert.ok(memory.reached?.hq)
  assert.deepEqual(g.hosted(cup), [wages])
  assert.equal(decoy.zone, 'installed')
  assert.equal(g.runner.credits, 0)
})

test('Pinhole needs a removable target and enough left to pay after the event', () => {
  const g = fixture()
  const cohort = rez(g, 'cohort_guidance_program', 'new')
  rez(g, 'palisade', cohort.server)
  add(g, 'pinhole_threading')
  const pilot = hardPilot(g, 'runner', { cohort_guidance_program: 1, regenesis: 3 })
  g.runner.credits = 2
  assert.notEqual(action(g, pilot).id, 'pinhole_threading')
  g.runner.credits++
  const move = action(g, pilot)
  assert.equal(move.id, 'pinhole_threading')
  play(move.exec!(), pilot)
  assert.equal(cohort.zone, 'discard')
})

test('Pinhole never collects an agenda from the entrance or a known agenda in another root', () => {
  const g = fixture()
  const prize = put(g, 'send_a_message', 'new')
  rez(g, 'palisade', prize.server)
  add(g, 'send_a_message', 'discard').faceup = true
  add(g, 'pinhole_threading')
  const move = action(g, hardPilot(g, 'runner', pd.cards, { knownRoots: { [prize.uid]: prize.id } }))
  assert.equal(move.kind, 'run')
  assert.equal(move.server, 'archives')
})

test('Companions fund a blind Pinhole against the same open list regardless of the hidden title', () => {
  for (const id of ['humanoid_resources', 'send_a_message']) {
    const g = fixture(pd.identity, library.nrdb99237.identity)
    const target = put(g, id, 'new')
    rez(g, 'scatter_field', target.server)
    put(g, 'mystic_maemi').counters.credit = 1
    put(g, 'fencer_fueno').counters.credit = 1
    add(g, 'pinhole_threading')
    add(g, 'finality')
    g.runner.credits = 4
    const pilot = hardPilot(g, 'runner', pd.cards)
    const move = action(g, pilot)
    assert.equal(move.id, 'pinhole_threading')
    play(move.exec!(), pilot)
    assert.equal(target.zone, id === 'humanoid_resources' ? 'discard' : 'installed')
    assert.equal(g.runner.credits, 4)
  }
})

test('With too few cards to survive Hostile Architecture, host the target or leave it alone', () => {
  for (const host of [false, true]) {
    const g = fixture()
    rez(g, 'hostile_architecture', 'new')
    const cohort = rez(g, 'cohort_guidance_program', 'new')
    rez(g, 'palisade', cohort.server)
    const cup = host && put(g, 'cupellation')
    add(g, 'pinhole_threading')
    add(g, 'deep_dive')
    const pilot = hardPilot(g, 'runner', { hostile_architecture: 1, cohort_guidance_program: 1, regenesis: 3 })
    const move = action(g, pilot)
    if (!cup) assert.notEqual(move.id, 'pinhole_threading')
    else {
      assert.equal(move.id, 'pinhole_threading')
      play(move.exec!(), pilot)
      assert.deepEqual(g.hosted(cup), [cohort])
      assert.equal(g.runner.hand.length, 1)
    }
  }
})
