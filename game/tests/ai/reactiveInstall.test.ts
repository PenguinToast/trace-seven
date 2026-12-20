import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { run } from '../../ai/runner/runs.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('Forecast a heap install against a known stop, including the break after installation', () => {
  const g = fixture()
  const chip = put(g, 'reboot_clone_chip')
  add(g, 'mimic', 'discard')
  const breaker = add(g, 'corroder', 'discard')
  const guard = rez(g, 'ice_wall', 'new')
  const agenda = put(g, 'project_atlas', guard.server)
  agenda.faceup = true
  const site = guard.server!
  const path = (credits: number) => {
    g.runner.credits = credits
    const x = context(g.project('runner'), 'hard', {}, {})
    return run(x, x.server(site)!).prize
  }
  assert.ok(!path(2))
  assert.equal(path(3), 2)
  rez(g, 'ice_wall', site)
  assert.ok(!path(3))
  assert.equal(path(4), 2)
  play(g.makeRun(site), hardPilot(g, 'runner', {}))
  assert.ok(g.runner.scored.includes(agenda))
  assert.equal(g.runner.credits, 0)
  assert.equal(chip.zone, 'discard')
  assert.equal(breaker.zone, 'installed')
})

test('A stack search leaves a reusable breaker, but another class requires a second tutor', () => {
  const g = fixture()
  const site = rez(g, 'ice_wall', 'new').server!
  rez(g, 'ice_wall', site)
  put(g, 'project_atlas', site).faceup = true
  put(g, 'self_modifying_code')
  add(g, 'corroder', 'deck')
  add(g, 'gordian_blade', 'deck')
  const decklist = { self_modifying_code: 1, corroder: 1, gordian_blade: 1, sure_gamble: 8 }
  const path = () => {
    const x = context({ ...g.project('runner'), decklist }, 'hard', {}, {})
    return run(x, x.server(site)!).prize
  }
  g.runner.credits = 6
  assert.equal(path(), 2)
  rez(g, 'enigma', site)
  g.runner.credits = 20
  assert.ok(!path())
  put(g, 'self_modifying_code')
  decklist.self_modifying_code++
  assert.equal(path(), 2)
  const memory: Memory = {}
  play(g.makeRun(site), d => {
    if (d.side !== 'runner') return next(d)
    const v = { ...decisionView(g, d), decklist }
    return v.actions.indexOf(decide(v, 'hard', memory, {}).action)
  })
  assert.equal(g.runner.scored.length, 1)
  assert.equal(g.runner.discard.filter(f => f.id === 'self_modifying_code').length, 2)
})

test('Two tutors need separate copies of a breaker that trashes after the encounter', () => {
  const g = fixture()
  const site = rez(g, 'ice_wall', 'new').server!
  rez(g, 'ice_wall', site)
  put(g, 'project_atlas', site).faceup = true
  put(g, 'self_modifying_code')
  put(g, 'self_modifying_code')
  const path = (crypsis: number) => {
    const decklist = { self_modifying_code: 2, crypsis, sure_gamble: 8 }
    const x = context({ ...g.project('runner'), decklist }, 'hard', {}, {})
    return run(x, x.server(site)!).prize
  }
  add(g, 'crypsis', 'deck')
  assert.ok(!path(1))
  add(g, 'crypsis', 'deck')
  assert.equal(path(2), 2)
})

test('Search or recover a weakening virus only when the active ice can fall on this encounter', () => {
  for (const heap of [true, false]) {
    const g = fixture()
    const id = heap ? 'reboot_clone_chip' : 'self_modifying_code'
    put(g, id)
    const sucker = put(g, 'datasucker')
    const virus = add(g, 'reboot_parasite', heap ? 'discard' : 'deck')
    const decoy = rez(g, 'ice_wall', 'hq')
    const guard = rez(g, 'wall_of_static', 'new')
    const agenda = put(g, 'project_atlas', guard.server)
    agenda.faceup = true
    const site = guard.server!, decklist = { [id]: 1, datasucker: 1, reboot_parasite: 1, sure_gamble: 8 }
    g.runner.credits = 3 + (heap ? 0 : 2)
    const path = (counters: number) => {
      sucker.counters.virus = counters
      const x = context({ ...g.project('runner'), decklist }, 'hard', {}, {})
      return run(x, x.server(site)!).prize
    }
    assert.ok(!path(2))
    assert.equal(path(3), 2)
    const memory: Memory = {}
    play(g.makeRun(site), d => {
      if (d.side !== 'runner') return next(d)
      const v = decisionView(g, d)
      v.decklist = decklist
      const pick = decide(v, 'hard', memory, {})
      return v.actions.indexOf(pick.action)
    })
    assert.equal(decoy.zone, 'installed')
    assert.equal(guard.zone, 'discard')
    assert.equal(virus.zone, 'discard')
    assert.ok(g.runner.scored.includes(agenda))
  }
})

test('Two layers cannot spend the same heap installer or weakening counters twice', () => {
  const g = fixture()
  const guard = rez(g, 'ice_wall', 'new')
  rez(g, 'ice_wall', guard.server)
  put(g, 'project_atlas', guard.server).faceup = true
  const sucker = put(g, 'datasucker')
  for (let i = 0; i < 2; i++) add(g, 'parasite', 'discard')
  put(g, 'clone_chip')
  const path = (counters: number) => {
    sucker.counters.virus = counters
    const x = context(g.project('runner'), 'hard', {}, {})
    return run(x, x.server(guard.server!)!).prize
  }
  assert.ok(!path(2))
  put(g, 'clone_chip')
  assert.ok(!path(1))
  assert.equal(path(2), 2)
  play(g.makeRun(guard.server!), hardPilot(g, 'runner', {}))
  assert.equal(g.runner.scored.length, 1)
})

test('Use a discounted hosted decoder on the current run even when its normal install is too expensive', () => {
  const g = fixture()
  g.runner.deck.length = 0
  const decoder = add(g, 'reboot_yog_0', 'deck')
  add(g, 'corroder', 'deck')
  add(g, 'sure_gamble', 'deck')
  const source = put(g, 'street_peddler')
  g.corp.deck.length = 0
  const agenda = add(g, 'project_atlas', 'deck')
  rez(g, 'enigma', 'rd')
  g.runner.credits = 4
  g.corp.badPub = 1
  play(g.makeRun('rd'), hardPilot(g, 'runner', {}))
  assert.equal(source.zone, 'discard')
  assert.equal(decoder.zone, 'installed')
  assert.ok(g.runner.scored.includes(agenda))
})

test('Reinstalling a spent counter tool can open multiple layers, but only with its fresh counters', () => {
  for (const extra of [true, false]) {
    const g = fixture()
    put(g, 'reboot_clone_chip')
    const breaker = add(g, 'reboot_d4v1d', 'discard')
    const site = rez(g, 'hadrians_wall', 'new').server!
    rez(g, extra ? 'hadrians_wall' : 'tollbooth', site)
    const prize = put(g, 'project_atlas', site)
    prize.faceup = true
    g.runner.credits = 12
    const x = context(g.project('runner'), 'hard', {}, {})
    const forecast = run(x, x.server(site)!)
    if (extra) assert.ok(!forecast.prize)
    else {
      assert.equal(forecast.prize, 2)
      play(g.makeRun(site), hardPilot(g, 'runner', {}))
      assert.ok(g.runner.scored.includes(prize))
      assert.equal(breaker.counters.power ?? 0, 0)
    }
  }
})

test('A virus installation bonus can remove a strength-one host during the run', () => {
  const g = fixture()
  put(g, 'clone_chip')
  add(g, 'parasite', 'discard')
  const site = rez(g, 'ice_wall', 'new').server!
  const prize = put(g, 'project_atlas', site)
  prize.faceup = true
  g.runner.credits = 8
  const path = () => {
    const x = context(g.project('runner'), 'hard', {}, {})
    return run(x, x.server(site)!).prize
  }
  assert.ok(!path())
  put(g, 'grimoire')
  assert.equal(path(), 2)
  play(g.makeRun(site), hardPilot(g, 'runner', {}))
  assert.ok(g.runner.scored.includes(prize))
})
