import assert from 'node:assert/strict'
import test from 'node:test'
import type { Memory } from '../../ai.ts'
import type { Match } from '../../engine.ts'
import { add, fixture, play, put, rez, run } from '../rulings/rigCases.ts'
import { decision, window } from './rezPilot.ts'

function actions(m: Match, clicks: number) {
  m.active = 'corp'
  m.corp.clicks = clicks
  const memory: Memory = {}
  play(m['actionPhase']('corp', m.corp), d => decision(m, d, 'hard', memory))
}

test('Humanoid Resources waits for three usable clicks and spends them on the asset', () => {
  const m = fixture()
  const asset = put(m, 'humanoid_resources', 'new')
  actions(m, 2)
  assert.equal(asset.rezzed, false)
  actions(m, 3)
  assert.equal(asset.zone, 'discard')
})

test('A full HQ keeps Spin Doctor hidden until Archives is threatened, then recycles the agenda', () => {
  const m = fixture()
  const doctor = put(m, 'spin_doctor', 'new')
  const agenda = add(m, 'off_the_books', 'discard')
  for (let i = 0; i < 5; i++) add(m, 'hedge_fund')
  m.active = 'corp'
  window(m, 'response')
  assert.equal(doctor.rezzed, false)
  m.active = 'runner'
  run(m, undefined, 'archives')
  window(m, 'approach-server')
  assert.equal(m.corp.hand.length, 7)
  assert.equal(agenda.zone, 'deck')
})

test('Trieste waits for the ice rez and targets the approaching bioroid over other legal choices', () => {
  const m = fixture()
  rez(m, 'ansel_1_0', 'hq')
  const ice = put(m, 'ansel_1_0', 'rd')
  const model = put(m, 'trieste_model_bioroids', 'new')
  actions(m, 0)
  assert.equal(model.rezzed, false)
  m.active = 'runner'
  run(m, ice)
  window(m, 'approach-ice')
  assert.equal(m.mod('preventBreak', ice), 1)
})

test('Harvester precedes the ice only when the Corp can afford both rezzes', () => {
  for (const funded of [true, false]) {
    const m = fixture()
    const ice = put(m, 'palisade', 'rd')
    const asset = put(m, 'cybersand_harvester', 'new')
    m.corp.credits = ice.card.cost! + (funded ? 2 : 0)
    run(m, ice)
    window(m, 'approach-ice')
    assert.equal(ice.rezzed, true)
    assert.equal(asset.counters.credit ?? 0, funded ? 2 : 0)
  }
})

test('Prāna Condenser waits for net damage at the current window', () => {
  for (const [id, rezzed] of [['neural_katana', true], ['fairchild_3_0', false], ['flare', false]] as const) {
    const m = fixture()
    const ice = rez(m, id, 'rd')
    const condenser = put(m, 'prana_condenser', 'new')
    run(m, ice)
    window(m, 'approach-ice')
    assert.equal(condenser.rezzed, rezzed, id)
  }
  for (const breach of [true, false]) {
    const m = fixture()
    const agenda = put(m, 'fetal_ai', 'new')
    const condenser = put(m, 'prana_condenser', 'new')
    for (let i = 0; i < 4; i++) add(m, 'sure_gamble')
    agenda.counters.advancement = 5
    if (breach) {
      run(m, undefined, agenda.server)
      window(m, 'approach-server')
    } else {
      actions(m, 1)
      assert.equal(agenda.zone, 'scored')
    }
    assert.equal(condenser.rezzed, breach)
  }
})

test('A facedown B-1001 saves the tag until an agenda is at risk on another server', () => {
  const m = fixture()
  const asset = put(m, 'b_1001', 'new')
  m.runner.tags = 1
  run(m, undefined, 'archives')
  window(m, 'approach-server')
  assert.equal(asset.rezzed, false)
  const attack = run(m, undefined, 'rd')
  window(m, 'approach-server')
  assert.equal(attack.ended, true)
  assert.equal(m.runner.tags, 0)
})

test('The Magistrate rezzes just before scoring and collects the credit loss', () => {
  const m = fixture()
  const asset = put(m, 'magistrate_revontulet', 'new')
  const agenda = put(m, 'off_the_books', 'new')
  const before = m.runner.credits
  agenda.counters.advancement = 2
  actions(m, 0)
  assert.equal(asset.rezzed, false)
  actions(m, 1)
  assert.equal(agenda.zone, 'scored')
  assert.equal(m.runner.credits, before - 3)
})

test('Wage Workers refunds the third credit action but stays hidden when only two are taken', () => {
  for (const clicks of [2, 3]) {
    const m = fixture()
    const workers = put(m, 'wage_workers', 'new')
    m.corp.credits = 0
    actions(m, clicks)
    assert.equal(workers.rezzed, clicks === 3)
    assert.equal(m.flags.actions, clicks === 3 ? 4 : 2)
  }
})

test('Synchrocyclotron opens a two-click install and Flood the Market score', () => {
  const m = fixture()
  const machine = put(m, 'synchrocyclotron', 'new')
  put(m, 'palisade', machine.server)
  put(m, 'palisade', put(m, 'spin_doctor', 'new').server)
  put(m, 'palisade', 'new')
  const agenda = add(m, 'off_the_books')
  add(m, 'flood_the_market')
  m.corp.credits = 6
  actions(m, 2)
  assert.equal(machine.rezzed, true)
  assert.equal(agenda.zone, 'scored')
})
