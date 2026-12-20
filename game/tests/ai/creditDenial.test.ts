import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { iceFee } from '../../ai/encounters.ts'
import { run } from '../../ai/runner/runs.ts'
import { add, fixture, play, put, rez, use } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

test('Siphon cannot take the credits already spent boosting a trace on the way in', () => {
  const g = fixture('weyland_consortium_building_a_better_world', 'kate_mac_mccaffrey_digital_tinker')
  rez(g, 'viper', 'hq')
  g.corp.hand.length = 0
  g.corp.credits = 5
  g.runner.credits = 12
  add(g, 'account_siphon')
  for (let i = 0; i < 3; i++) add(g, 'surfer')
  function siphon() {
    g.check()
    const x = context(g.project('runner'), 'hard', {}, { viper: 1, project_atlas: 3 })
    return run(x, x.server('hq')!, 'account_siphon').score
  }
  assert.ok(siphon() < 0)
  put(g, 'gordian_blade')
  assert.ok(siphon() > 0)
})

test('Knight uses its click to cover a locked server and stays hosted for the run', () => {
  const g = fixture(undefined, 'reina_roja_freedom_fighter')
  const knight = put(g, 'knight')
  rez(g, 'ice_wall', 'hq')
  const target = rez(g, 'tollbooth', 'rd')
  put(g, 'corroder')
  const pilot = hardPilot(g, 'runner', { tollbooth: 2, ice_wall: 2 })
  const next = () => {
    const options = [...g['clickActions']('runner')]
    return options[pilot({ side: 'runner', phase: 'action', options })]
  }
  assert.equal(next().card, knight.uid)
  use(g, knight, 'action', pilot)
  assert.equal(knight.host, target)
  assert.notEqual(next().card, knight.uid)
})

test('Rook taxes every unrezzed layer on its server while Xanadu applies to either central', () => {
  const g = fixture()
  const rook = put(g, 'rook')
  put(g, 'xanadu')
  put(g, 'ice_wall', 'hq')
  put(g, 'enigma', 'rd')
  put(g, 'ice_wall', 'rd')
  use(g, rook, 'action', hardPilot(g, 'runner', { ice_wall: 2, enigma: 1 }))
  assert.equal(rook.host?.server, 'rd')
  const x = context(g.project('corp'), 'hard', {})
  for (const site of x.v.servers)
    for (const ice of site.ice)
      if (ice.id === 'ice_wall') assert.equal(iceFee(x, ice, site), site.id === 'rd' ? 4 : 2)
})

test('Vamp empties the Corp bank to open R&D only when the Runner can clear the tag and follow up', () => {
  function attack(credits: number) {
    const g = fixture()
    put(g, 'ice_wall', 'rd')
    add(g, 'hedge_fund')
    g.corp.credits = 6
    g.runner.credits = credits
    play(g.play(add(g, 'vamp')), hardPilot(g, 'runner', { ice_wall: 1 }))
    return [g.runner.credits, g.corp.credits, g.runner.tags]
  }
  assert.deepEqual(attack(14), [8, 0, 1])
  assert.deepEqual(attack(7), [7, 6, 0])
})

test('Leela opens a central for the Siphon in grip after stealing an agenda', () => {
  const g = fixture(undefined, 'leela_patel_trained_pragmatist')
  const target = put(g, 'ice_wall', 'hq')
  put(g, 'wall_of_static', 'rd')
  const agenda = put(g, 'project_atlas', 'new')
  add(g, 'account_siphon')
  play(g.makeRun(agenda.server!), hardPilot(g, 'runner', { project_atlas: 1, ice_wall: 1 }))
  assert.equal(target.zone, 'hand')
})

test('Geist derezzes expensive ice with Crescentus after a full break', () => {
  const g = fixture(undefined, 'armand_geist_walker_tech_lord')
  const ice = rez(g, 'tollbooth', 'rd')
  put(g, 'gordian_blade')
  put(g, 'tech_trader')
  const device = put(g, 'crescentus')
  play(g.makeRun('rd'), hardPilot(g, 'runner', { tollbooth: 1, hedge_fund: 3 }))
  assert.equal(device.zone, 'discard')
  assert.ok(!ice.rezzed)
})

test('Breach income is capped by the remaining bank even if HQ is empty', () => {
  const g = fixture()
  const event = add(g, 'diversion_of_funds')
  const value = (credits: number) => {
    g.corp.credits = credits
    const x = context(g.project('runner'), 'hard', {})
    return run(x, x.server('hq')!, event.id).score
  }
  assert.equal(value(7), value(5))
  assert.ok(value(5) > value(3))
  assert.ok(value(0) < value(3))
  play(g.play(event), hardPilot(g, 'runner'))
  assert.equal(g.corp.credits, 0)
})

test('A known payable HQ steal keeps its value without adding the optional credit transfer', () => {
  const g = fixture()
  const list = { project_atlas: 1, hedge_fund: 8 }
  const agenda = add(g, 'project_atlas')
  g.revealCards('corp', [agenda])
  const event = add(g, 'diversion_of_funds')
  const value = (credits: number) => {
    g.corp.credits = credits
    const x = context(g.project('runner'), 'hard', {}, list)
    x.opponent!.held = [agenda.id]
    return run(x, x.server('hq')!, event.id)
  }
  assert.deepEqual(value(0), value(5))
  play(g.play(event), hardPilot(g, 'runner', list))
  assert.equal(g.corp.credits, 5)
  assert.ok(g.runner.scored.includes(agenda))
})
