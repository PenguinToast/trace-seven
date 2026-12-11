import test from 'node:test'
import assert from 'node:assert/strict'
import { answerQuestion } from '../../engine/effects.ts'
import {
  add, exercise, fixture, identity, idx, install, live, pass, start, step,
} from '../rulings/corpRulingsHelpers.ts'

test('Ping into B-1001 explains how the run ended and does not pay Valentina', () => {
  const g = fixture()
  const b = live(g, 'b_1001')
  const ice = install(g, 'ping', 'rd')
  install(g, 'valentina_ferreira_carvalho')
  g.active = 'runner'
  const credits = g.runner.credits
  exercise(g.makeRun('rd'), (d) => {
    if (d.side === 'corp' && idx(d, ice) >= 0) return idx(d, ice)
    if (d.side === 'corp' && idx(d, b) >= 0) return idx(d, b)
    return pass(d)
  })
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.credits, credits)
  for (const seat of ['corp', 'runner'] as const) {
    assert.deepEqual(g.project(seat).log.slice(-3), [
      'Runner takes 1 tag · Ping',
      'Corp uses B-1001 · removes 1 tag to end the run',
      'B-1001 ends the run',
    ])
  }
})

test('Valentina pays the Runner for No Free Lunch during the Corp turn', () => {
  const g = fixture()
  install(g, 'valentina_ferreira_carvalho')
  const lunch = install(g, 'no_free_lunch')
  g.runner.tags = 1
  g.apply('runner', 'windows')
  step(g, 'keep')
  step(g, 'keep')
  const v = g.project('runner')
  assert.equal(v.active, 'corp')
  const remove = v.actions.find((a) => a.card === lunch.uid && a.abilityMode === 'remove-tag')!
  g.apply('runner', remove.key)
  assert.equal(g.runner.credits, v.runner.credits + 1)
  assert.ok(g.project('corp').log.includes('Runner uses No Free Lunch · removes 1 tag'))
})

test('untagged liability ice pays its automatic bad publicity before Editorial Division can interrupt', () => {
  for (const id of ['piranhas', 'valentao']) {
    const g = fixture()
    const editor = identity(g, 'editorial_division_ad_nihilum')
    const ice = install(g, id, 'rd')
    g.corp.credits = 5
    const pending = g.rez(ice).next()
    assert.ok(!pending.done)
    assert.equal(pending.value.focus, editor)
    assert.deepEqual([g.corp.credits, g.corp.badPub, ice.rezzed], [0, 1, false])
    const decline = pending.value.options.findIndex(o => o.answer === false)
    assert.ok(decline >= 0)
    assert.ok(answerQuestion(pending.value, decline).done)
    assert.deepEqual([g.corp.credits, g.corp.badPub, ice.rezzed], [0, 1, true])
  }
})

test('Synapse reacts after paying for liability ice while its identity is still hidden', () => {
  for (const id of ['piranhas', 'valentao']) {
    const g = fixture()
    identity(g, 'synapse_global_faster_than_thought')
    const ice = install(g, id, 'rd')
    add(g, 'offworld_office')
    g.runner.tags = 1
    g.corp.credits = 5
    let reacted = false
    exercise(g.rez(ice), (d) => {
      if (d.focus === ice) return idx(d, 'Remove 1 tag')
      assert.equal(d.focus, g.corp.identity)
      assert.equal(g.runner.tags, 0)
      assert.equal(g.corp.credits, 0)
      assert.equal(ice.rezzed, false)
      const log = g.project('runner').log
      assert.ok(log.includes('Corp removes 1 tag to rez ice'))
      assert.ok(log.every((line) => !line.includes(ice.card.title)))
      reacted = true
      return pass(d)
    })
    assert.ok(reacted && ice.rezzed)
    assert.ok(g.project('runner').log.includes('Corp rezzes ' + ice.card.title + ' for 5 credits'))
  }
})

test('Oracle Thinktank’s recovery belongs to the Corp even in the Runner score area', () => {
  const g = fixture()
  const oracle = add(g, 'oracle_thinktank')
  g.move(oracle, 'scored', 'runner')
  g.runner.tags = 1
  start(g)
  step(g, 'ability', oracle)
  assert.equal(oracle.zone, 'deck')
  assert.ok(g.project('runner').log.includes('Corp uses Oracle Thinktank · removes 1 tag'))
})
