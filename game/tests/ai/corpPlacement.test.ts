import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { installIce } from '../../ai/corp/icePlacement.ts'
import { observeDecision } from '../../ai/memory.ts'
import { skip } from '../../ai/shared.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'

test('A spare layer can move the last winning steal from HQ to a funded scoring remote', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 2
  g.runner.credits = 8
  g.runner.extraPoints = g.goal - 2
  g.check()
  const site = rez(g, 'palisade', 'new').server
  add(g, 'project_ingatan')
  const layer = add(g, 'palisade')
  add(g, 'end_of_the_line')
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  function choose(credits: number, gauss: number) {
    g.corp.credits = credits
    g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
    return decide(g.project('corp'), 'hard', {}, { gauss, boomerang: 2 }).action
  }
  // Boomerang can answer either layer. Gauss could answer both.
  assert.equal(choose(12, 0).server, site)
  assert.equal(choose(12, 2).server, 'hq')
  assert.equal(choose(5, 0).server, 'hq')
  play(g.install(layer, site, Infinity))
  g.corp.clicks = 1
  assert.equal(choose(11, 0).id, 'project_ingatan')
})

test('A new outer layer must leave enough money to improve the whole route', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 1
  put(g, 'palisade', 'hq')
  const agent = add(g, 'virtual_service_agent')
  add(g, 'offworld_office')
  function quote(credits: number) {
    g.corp.credits = credits
    g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
    const x = context(g.project('corp'), 'hard', {}, { red_team: 3 })
    return installIce(x, x.server('hq')!, x.face(agent.uid)!, false)
  }
  // One credit to install would strand the three-credit Palisade.
  assert.equal(quote(3), skip)
  assert.notEqual(quote(6), skip)
})

test('Reinforce a cheap R&D against listed multiaccess while copies and agendas remain', () => {
  const g = fixture('nbn_reality_plus', 'rene_loup_arcemont_party_animal')
  g.active = 'corp'
  g.corp.clicks = 1
  rez(g, 'tithe', 'rd')
  const ice = add(g, 'palisade')
  add(g, 'sure_gamble')
  add(g, 'sure_gamble')
  g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
  function priority(copies: number, agendas = 1) {
    const v = g.project('corp')
    v.decklist = { hedge_fund: v.corp.deck - agendas, tithe: 1, palisade: 1, offworld_office: agendas }
    const x = context(v, 'hard', {}, { finality: copies, sure_gamble: 10 - copies })
    return installIce(x, x.server('rd')!, x.face(ice.uid)!, false).score
  }
  assert.ok(priority(3) > 10)
  assert.ok(priority(0) < 10)
  assert.ok(priority(3, 0) < 10)
  for (let i = 0; i < 3; i++) add(g, 'finality', 'discard').faceup = true
  assert.equal(priority(3), priority(0))
})

test('Only a remote can fuel operations that reward spreading ice across assets', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 1
  const site = put(g, 'regolith_mining_license', 'new').server!
  const ice = add(g, 'palisade')
  g.corp.credits = 0
  g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
  const v = g.project('corp')
  v.decklist = { hedge_fund: 6, fully_operational: 2, regolith_mining_license: 1, palisade: 1 }
  const x = observeDecision(v, 'hard', {}, { red_team: 3 })
  assert.notEqual(installIce(x, x.server(site)!, x.face(ice.uid)!, true), skip)
  assert.equal(installIce(x, x.server('rd')!, x.face(ice.uid)!, false), skip)
})
