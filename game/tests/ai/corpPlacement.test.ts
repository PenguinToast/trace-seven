import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { installIce } from '../../ai/corp/icePlacement.ts'
import { observeDecision } from '../../ai/memory.ts'
import { skip } from '../../ai/shared.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('Build a two-layer remote against a single bypass unless a central steal could win', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 2
  g.corp.credits = 13
  g.runner.credits = 0
  put(g, 'malandragem').counters.power = 2
  put(g, 'curupira')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  add(g, 'daily_casts')
  rez(g, 'semak_samun', 'hq')
  rez(g, 'semak_samun', 'hq')
  rez(g, 'anemone', 'rd')
  rez(g, 'flyswatter', 'rd')
  const ice = [add(g, 'semak_samun'), add(g, 'phoneutria')]
  add(g, 'fujii_asset_retrieval')
  add(g, 'false_lead')
  function choose(points: number) {
    g.runner.extraPoints = points
    g.check()
    const v = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
    return decide(v, 'hard', {}, { malandragem: 1, curupira: 1, sure_gamble: 3, daily_casts: 1 }).action
  }
  assert.equal(choose(g.goal - 1).server, 'hq')
  const a = choose(0)
  assert.equal(a.server, 'new')
  const first = ice.find(f => f.uid === a.card)!
  play(g.install(first, 'new', Infinity))
  g.corp.clicks--
  const next = choose(0)
  assert.equal(next.server, first.server)
  assert.equal(next.card, ice.find(f => f !== first)!.uid)
})

test('A surplus income asset can free a safe scoring remote while another copy is active', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 3
  const room = rez(g, 'palisade', 'new').server!
  rez(g, 'balanced_coverage', room)
  const agenda = add(g, 'offworld_office')
  const choose = () => {
    const v = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
    return decide(v, 'hard', {}, { gauss: 1, sure_gamble: 8 }).action
  }
  assert.notEqual(choose().card, agenda.uid)
  rez(g, 'balanced_coverage', 'new')
  const install = choose()
  assert.equal(install.card, agenda.uid)
  assert.equal(install.server, room)
  put(g, 'gauss')
  assert.notEqual(choose().card, agenda.uid)
})

test('When every HQ card is an agenda, threaten the smallest score behind comparable ice', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.credits = 19
  g.runner.credits = 1
  put(g, 'malandragem').counters.power = 2
  put(g, 'curupira')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  const room = put(g, 'phoneutria', 'new').server!
  put(g, 'semak_samun', room)
  rez(g, 'semak_samun', 'hq')
  put(g, 'semak_samun', 'hq')
  add(g, 'fujii_asset_retrieval')
  add(g, 'see_how_they_run')
  add(g, 'longevity_serum')
  add(g, 'false_lead')
  add(g, 'false_lead')
  function choose() {
    const v = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
    return decide(v, 'hard', {}, { malandragem: 1, curupira: 1, sure_gamble: 3 }).action
  }
  assert.equal(choose().id, 'false_lead')
  assert.equal(choose().server, room)
  rez(g, 'palisade', 'hq')
  rez(g, 'palisade', 'hq')
  assert.notEqual(choose().server, room)
})

test('Cover HQ on a scoring turn only if the ice can deny steals and both servers are funded', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 1
  g.runner.credits = 16
  const room = put(g, 'palisade', 'new').server
  const agenda = put(g, 'offworld_office', room)
  add(g, 'project_ingatan')
  add(g, 'palisade')
  add(g, 'hedge_fund')
  function choose(credits: number) {
    g.corp.credits = credits
    const v = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
    return decide(v, 'hard', {}, { gauss: 1 }).action
  }
  // Offworld needs one advance now to finish with three clicks tomorrow.
  assert.equal(choose(6).kind, 'advance')
  agenda.counters.advancement = 1
  assert.equal(choose(5).id, 'hedge_fund')
  assert.equal(choose(6).server, 'hq')
  put(g, 'gauss')
  assert.equal(choose(6).id, 'hedge_fund')
})

test('Conduit makes guarding R&D worth a spare click on the agenda install turn', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 1
  g.corp.credits = 8
  put(g, 'project_ingatan', put(g, 'palisade', 'new').server)
  add(g, 'palisade')
  add(g, 'hedge_fund')
  add(g, 'offworld_office', 'deck')
  add(g, 'offworld_office', 'deck')
  function choose() {
    const v = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
    v.decklist = { palisade: 2, hedge_fund: 9, offworld_office: 2, project_ingatan: 1 }
    return decide(v, 'hard', {}, { gauss: 1, conduit: 1 }).action
  }
  assert.equal(choose().id, 'hedge_fund')
  put(g, 'conduit')
  assert.equal(choose().server, 'rd')
})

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

test('Use the first click to reinforce HQ when Gauss can afford one Pharos but not two', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 3
  rez(g, 'pharos', 'hq')
  put(g, 'gauss')
  g.corp.credits = 10
  g.runner.extraPoints = g.goal - 2
  add(g, 'pharos')
  add(g, 'offworld_office')
  add(g, 'offworld_office')
  add(g, 'end_of_the_line')
  g.check()
  function choose(credits: number) {
    g.runner.credits = credits
    const v = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
    return decide(v, 'hard', {}, { gauss: 1, sure_gamble: 1 }).action
  }
  assert.equal(choose(3).server, 'hq')
  // A rich Runner can still steal from the thinner HQ.
  assert.equal(choose(20).server, 'new')
})

test('A funded scoring window can beat guarding the agendas together in HQ', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 3
  g.runner.credits = 6
  const ice = add(g, 'palisade')
  add(g, 'offworld_office')
  add(g, 'offworld_office')
  function choose(credits: number) {
    g.corp.credits = credits
    g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
    return decide(g.project('corp'), 'hard', {}, { unity: 1 }).action
  }
  // Three to rez, one advance today and three next turn.
  assert.equal(choose(6).server, 'hq')
  assert.equal(choose(7).server, 'new')
  play(g.install(ice, 'new', Infinity))
  g.corp.clicks = 2
  assert.equal(choose(7).server, ice.server)
  assert.equal(choose(7).id, 'offworld_office')
})

test('Use the Petty Cash in Archives first to preserve all three clicks for the remote', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.credits = 7
  add(g, 'palisade')
  add(g, 'offworld_office')
  add(g, 'petty_cash')
  const refund = add(g, 'petty_cash', 'discard')
  const pilot = hardPilot(g, 'corp', { unity: 1 })
  const pick = () => {
    const options = [...g['basics']('corp')]
    return options[pilot({ phase: 'action', side: 'corp', options })]
  }
  const first = pick()
  assert.equal(first.card, refund.uid)
  play(first.exec!(), pilot)
  assert.equal(g.corp.clicks, 3)
  assert.equal(g.corp.credits, 9)
  assert.equal(pick().server, 'new')
})

test('A deck with scarce ice prepares a remote before the turn it must install and advance twice', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 1
  g.corp.credits = 15
  rez(g, 'palisade', 'hq')
  rez(g, 'palisade', 'rd')
  add(g, 'palisade')
  add(g, 'melies_city_luxury_line')
  g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
  const v = g.project('corp')
  v.decklist = { palisade: 3, melies_city_luxury_line: 3, nico_campaign: 3, regolith_mining_license: 3, hedge_fund: 3 }
  assert.equal(decide(v, 'hard', {}, { unity: 1 }).action.server, 'new')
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

test('An advanced ambush mimics a winning score even when variation favors a fresh server', () => {
  for (const id of ['cerebral_overwriter', 'reboot_cerebral_overwriter', 'urtica_cipher']) {
    const g = fixture()
    g.active = 'corp'
    g.corp.clicks = 3
    g.corp.credits = id === 'urtica_cipher' ? 4 : 7
    g.runner.credits = 20
    g.runner.extraPoints = g.corp.extraPoints = g.goal - 2
    put(g, 'cleaver')
    add(g, 'sure_gamble')
    const room = rez(g, 'palisade', 'new').server!
    put(g, 'palisade', 'new') // Can't pay 3 to rez after two advances and the access fee.
    rez(g, 'anemone', 'hq')
    for (let i = 0; i < 3; i++) add(g, 'seamless_launch')
    add(g, 'melies_city_luxury_line')
    const ambush = add(g, id)
    add(g, 'project_ingatan')
    g.check()
    const choose = () => {
      const v = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
      return decide(v, 'hard', {}, { cleaver: 1, sure_gamble: 1 }, true, 0.999).action
    }
    const first = choose()
    assert.equal(first.card, ambush.uid, id)
    assert.equal(first.server, room)
    play(g.install(ambush, room, Infinity))
    g.corp.clicks--
    assert.equal(choose().kind, 'advance', id)
  }
})
