import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import { cardAbilities } from '../../engine/actions.ts'
import { add, fixture, play, put, rez, run } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('Let a lone Skunkworks tax a funded fracter, but protect assets and stop access to other servers', () => {
  const g = fixture()
  const ice = put(g, 'palisade', 'new')
  put(g, 'gauss')
  g.serial++
  g.corp.credits = 3
  g.runner.credits = 7
  g.runner.clicks = 3
  function defends(source?: string) {
    run(g, ice)
    const options = cardAbilities(g, 'corp', { phase: 'approach-ice', rez: true })
    const v = decisionView(g, { side: 'corp', phase: 'approach-ice', options })
    if (source) v.runSource = { uid: 'event', id: source }
    v.actions.push({ kind: 'continue', key: 'pass', label: 'Leave unrezzed' })
    g.run = undefined
    return decide(v, 'hard', {}, { gauss: 1, pinhole_threading: 1 }).action.card === ice.uid
  }
  assert.ok(!defends())
  assert.ok(defends('pinhole_threading'))
  put(g, 'manegarm_skunkworks', ice.server)
  assert.ok(!defends())
  g.runner.credits = 1
  assert.ok(defends())
  g.runner.credits = 7
  put(g, 'nico_campaign', ice.server)
  assert.ok(defends())
})

test('Keep a paid Palisade against Gauss, but lock the last click against a decoder-only rig', () => {
  for (const fracter of [false, true]) {
    const g = fixture()
    const wall = rez(g, 'palisade', 'new')
    const hakarl = put(g, 'hakarl_1_0', 'hq')
    add(g, 'send_a_message')
    if (fracter) put(g, 'gauss')
    g.serial++
    put(g, 'euler')
    add(g, 'sure_gamble')
    g.runner.extraPoints = g.goal - 3
    g.check()
    g.runner.clicks = 1
    g.runner.credits = 9
    g.corp.credits = 5
    run(g, hakarl)
    play(g.rez(hakarl), hardPilot(g, 'corp', { gauss: 1, euler: 1 }))
    assert.equal(wall.rezzed, fracter)
    assert.equal(!!g.blockedIceSubtypes?.has('bioroid'), !fracter)
  }
})

test('Lock a bioroid guarding a second server when the Runner has time to switch targets', () => {
  const g = fixture()
  const tyr = rez(g, 'tyr', 'new')
  put(g, 'offworld_office', tyr.server)
  const wall = rez(g, 'palisade', 'new')
  const hakarl = put(g, 'hakarl_1_0', 'hq')
  put(g, 'gauss')
  g.runner.clicks = 3
  g.corp.credits = 5
  run(g, hakarl)
  play(g.rez(hakarl), hardPilot(g, 'corp', { gauss: 1 }))
  assert.ok(tyr.rezzed && !wall.rezzed && g.blockedIceSubtypes?.has('bioroid'))
})
