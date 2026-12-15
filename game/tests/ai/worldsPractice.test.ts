import assert from 'node:assert/strict'
import test from 'node:test'
import { cardAbilities } from '../../engine/actions.ts'
import { decide } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { responseRisk } from '../../ai/runner/targets.ts'
import type { Decision } from '../../engine/api.ts'
import { registry } from '../../registry.ts'
import { add, fixture, next, play, put, rez, use } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

type Game = ReturnType<typeof fixture>
const kill = { public_trail: 1, end_of_the_line: 1, hedge_fund: 3 }
const magdalene = 'magdalene_keino_chemutai_cryptarchitect'

function pilot(g: Game, side: 'runner' | 'corp', opponent: Record<string, number>, own?: Record<string, number>) {
  return (d: Decision) => {
    if (d.side !== side) return next(d)
    const view = decisionView(g, d)
    if (own) view.decklist = own
    return view.actions.indexOf(decide(view, 'hard', {}, opponent).action)
  }
}

function action(g: Game, opponent: Record<string, number> = kill) {
  const side = 'runner'
  const options = [...g['basics'](side), ...cardAbilities(g, side, { phase: 'action' })]
  g['current'] = { side, phase: 'action', options }
  return decide(g.project(side), 'hard', {}, opponent).action
}

test('Ritual earns an opening click while a late copy waits for next turn', () => {
  const g = fixture(undefined, magdalene)
  const ritual = add(g, 'ritual')
  assert.equal(action(g).card, ritual.uid)
  g.runner.clicks = 2
  assert.notEqual(action(g).card, ritual.uid)
  g.runner.clicks = 4
  g.runner.deck.length = 1
  assert.notEqual(action(g).card, ritual.uid)
})

test('Use the installed credit counters before paying for a second copy', () => {
  const g = fixture()
  const live = put(g, 'coalescence')
  const spare = add(g, 'coalescence')
  g.runner.credits = 2
  assert.equal(action(g).card, live.uid)
  live.counters.power = 0
  assert.equal(action(g).card, spare.uid)
  put(g, 'conduit')
  put(g, 'unity')
  assert.notEqual(action(g).card, spare.uid)
})

test('Magdalene can install a missing breaker at discard, but must be able to pay for it', () => {
  for (const credits of [1, 2]) {
    const g = fixture(undefined, magdalene)
    const gauss = add(g, 'gauss')
    for (let i = 0; i < 5; i++) add(g, 'pinhole_threading')
    g.runner.clicks = 0
    g.runner.credits = credits
    play(g['discardPhase']('runner'), pilot(g, 'runner', { hedge_fund: 3 }))
    assert.equal(gauss.zone, credits === 2 ? 'installed' : 'hand')
    assert.equal(g.runner.credits, credits === 2 ? 0 : credits)
  }
})

test('Magdalene installs a discarded copy even when another stays in the grip', () => {
  const g = fixture(undefined, magdalene)
  add(g, 'simulchip')
  add(g, 'simulchip')
  for (let i = 0; i < 4; i++) add(g, 'pinhole_threading')
  g.runner.credits = 1
  g.runner.clicks = 0
  play(g['discardPhase']('runner'), pilot(g, 'runner', kill))
  assert.equal(g.rig.filter(t => t.id === 'simulchip').length, 1)
  assert.equal(g.runner.hand.filter(t => t.id === 'simulchip').length, 1)
  assert.equal(g.runner.credits, 0)
})

test('A live first-program discount lets Magdalene replace spent income at full memory', () => {
  const g = fixture(undefined, magdalene)
  put(g, 'dzmz_optimizer')
  const spent = put(g, 'coalescence')
  spent.counters.power = 0
  while (g.memory() < g.maxMemory()) put(g, 'fermenter')
  g.serial += 2
  g.flags = {}
  const missing = add(g, 'gauss')
  for (let i = 0; i < 5; i++) add(g, 'pinhole_threading')
  g.runner.clicks = 0
  g.runner.credits = 1
  play(g['discardPhase']('runner'), pilot(g, 'runner', kill))
  assert.equal(missing.zone, 'installed')
  assert.equal(spent.zone, 'discard')
  assert.equal(g.runner.credits, 0)
})

test('A second program discount needs enough remaining programs that can still get cheaper', () => {
  for (const card of ['fermenter', 'gauss']) {
    const g = fixture(undefined, magdalene)
    put(g, 'dzmz_optimizer')
    g.runner.deck = []
    for (let i = 0; i < 3; i++) add(g, card, 'deck')
    add(g, 'deep_dive', 'deck')
    add(g, 'dzmz_optimizer')
    for (let i = 0; i < 5; i++) add(g, 'pinhole_threading')
    g.runner.clicks = 0
    const own = { dzmz_optimizer: 2, [card]: 3, deep_dive: 1, pinhole_threading: 5 }
    play(g['discardPhase']('runner'), pilot(g, 'runner', kill, own))
    assert.equal(g.rig.filter(t => t.id === 'dzmz_optimizer').length, card === 'gauss' ? 2 : 1)
  }
})

test('Extra clicks are worth the core damage only with a sustainable grip', () => {
  const g = fixture(undefined, magdalene)
  const boost = add(g, 'basilar_synthgland_2kvj')
  for (let i = 0; i < 3; i++) add(g, 'pinhole_threading')
  const safe = { hedge_fund: 3 }
  assert.equal(action(g, safe).card, boost.uid)
  assert.notEqual(action(g).card, boost.uid)
  g.runner.tags = 1
  assert.notEqual(action(g, safe).card, boost.uid)
  g.runner.tags = 0
  g.runner.hand.pop()
  assert.notEqual(action(g, safe).card, boost.uid)
})

test('Madani batches useful programs and keeps the stored breaker inactive until the encounter', () => {
  const g = fixture(undefined, magdalene)
  const console = put(g, 'madani')
  put(g, 'dzmz_optimizer')
  const wall = rez(g, 'palisade', 'rd')
  const gauss = add(g, 'gauss'), income = add(g, 'coalescence')
  add(g, 'pinhole_threading')
  add(g, 'pinhole_threading')
  const opponent = { palisade: 3, hedge_fund: 3 }
  const choose = pilot(g, 'runner', opponent)
  assert.equal(action(g, opponent).card, gauss.uid)
  g.runner.credits = 4
  assert.equal(action(g, opponent).abilityMode, 'host')
  use(g, console, 'action', choose)
  assert.equal(g.hosted(console).length, 2)
  assert.equal(action(g, opponent).abilityMode, 'install')
  use(g, console, 'paid', choose)
  assert.equal(income.zone, 'installed')
  assert.equal(gauss.zone, 'hosted')
  assert.equal(context(g.project('runner'), 'hard', {}, kill).breakers.length, 0)
  g.serial += 2
  g.flags = {}
  g.runner.credits = 2
  const agenda = add(g, 'offworld_office', 'deck')
  play(g.makeRun(wall.server!), choose)
  assert.equal(gauss.zone, 'installed')
  assert.equal(agenda.zone, 'scored')
})

test('An installed breaker on Muse covers ice, counts for Khusyuk and survives a program trade', () => {
  const g = fixture(undefined, magdalene)
  const opponent = { hedge_fund: 3, offworld_office: 1 }
  const choose = pilot(g, 'runner', opponent)
  put(g, 'dzmz_optimizer')
  put(g, 'simulchip')
  put(g, 'fermenter')
  const gauss = add(g, 'gauss', 'deck')
  const host = put(g, 'muse')
  assert.equal(gauss.host, host)
  const x = context(g.project('runner'), 'hard', {}, kill)
  assert.ok(x.breakers.some(t => t.uid === gauss.uid))
  const agenda = add(g, 'offworld_office', 'deck')
  add(g, 'hedge_fund', 'deck')
  add(g, 'hedge_fund', 'deck')
  // Two one-credit cards. The third two-credit card is nested on Muse.
  add(g, 'pinhole_threading')
  add(g, 'pinhole_threading')
  const search = add(g, 'khusyuk')
  assert.equal(action(g, opponent).card, search.uid)
  play(g.play(search), choose)
  assert.equal(agenda.zone, 'scored')
  const spent = put(g, 'coalescence')
  spent.counters.power = 0
  play(g.play(add(g, 'spec_work')), choose)
  assert.equal(spent.zone, 'discard')
  assert.equal(gauss.host, host)
  assert.equal(gauss.zone, 'installed')
})

test('A grip filter keeps the only payoff for a central sweep', () => {
  const g = fixture(undefined, magdalene)
  const spare = add(g, 'pinhole_threading')
  const payoff = add(g, 'deep_dive')
  const host = put(g, 'read_write_share', undefined, pilot(g, 'runner', kill))
  assert.equal(spare.host, host)
  assert.equal(payoff.zone, 'hand')
})

test('A fifth click funds two Deep Dive accesses through a breaker waiting on Madani', () => {
  const g = fixture()
  const host = put(g, 'madani')
  g.host(host, add(g, 'gauss'))
  rez(g, 'palisade', 'hq')
  add(g, 'hedge_fund')
  const first = add(g, 'offworld_office', 'deck')
  const second = add(g, 'superconducting_hub', 'deck')
  add(g, 'hedge_fund', 'deck')
  add(g, 'deep_dive')
  add(g, 'dr_nuka_vrolyck')
  add(g, 'pinhole_threading')
  const own = { deep_dive: 1, gauss: 1, madani: 1, dr_nuka_vrolyck: 1, pinhole_threading: 1 }
  const choose = pilot(g, 'runner', { palisade: 1, hedge_fund: 3, offworld_office: 1, superconducting_hub: 1 }, own)
  const pick = () => {
    const options = [...g['basics']('runner'), ...cardAbilities(g, 'runner', { phase: 'action' })]
    return options[choose({ side: 'runner', phase: 'action', options })]
  }
  g.runner.clicks = 5
  g.runner.credits = 2
  assert.notEqual(pick().kind, 'run')
  g.runner.credits = 7
  for (let i = 0; i < 3; i++) {
    const attempt = pick()
    assert.equal(attempt.kind, 'run')
    play(attempt.exec!(), choose)
  }
  assert.equal(g.runner.clicks, 2)
  const event = pick()
  assert.equal(event.id, 'deep_dive')
  play(event.exec!(), choose)
  assert.ok(g.runner.scored.includes(first) && g.runner.scored.includes(second))
  assert.equal(g.runner.clicks, 0)
})

test('An automatic Archives success still exposes a last-click install or income event to damage', () => {
  const g = fixture()
  g.corp.extraPoints = 4
  g.check()
  play(g.makeRun('archives'))
  const commission = add(g, 'creative_commission')
  for (let i = 0; i < 2; i++) add(g, 'pinhole_threading')
  const list = { measured_response: 1 }
  g.runner.clicks = 1
  g.runner.credits = 3
  assert.equal(action(g, list).kind, 'draw')
  assert.equal(action(g, { hedge_fund: 3 }).card, commission.uid)
  add(g, 'dr_nuka_vrolyck')
  assert.notEqual(action(g, list).kind, 'play')
  g.runner.credits = 4
  assert.equal(action(g, list).card, commission.uid)
})

test('Bank the prevention cost over two clicks when the stack cannot refill the grip', () => {
  const g = fixture()
  g.runner.extraPoints = 4
  g.check()
  play(g.makeRun('archives'))
  add(g, 'daily_casts')
  g.runner.deck.length = 1
  g.runner.clicks = 2
  g.runner.credits = 6
  assert.equal(action(g, { measured_response: 1 }).kind, 'credit')
})

test('A last-click steal can turn on lethal retaliation, unless it wins or stops a winning score', () => {
  const g = fixture()
  const target = put(g, 'sacrifice_zone_expansion', 'new')
  target.counters.advancement = 2
  for (let n = 0; n < 3; n++) add(g, 'pinhole_threading')
  g.runner.credits = 2
  g.runner.clicks = 1
  g.runner.extraPoints = 2
  g.check()
  const list = { measured_response: 1, sacrifice_zone_expansion: 1 }
  assert.notEqual(action(g, list).server, target.server)
  assert.equal(action(g, { sacrifice_zone_expansion: 1 }).server, target.server)
  g.corp.extraPoints = 5
  g.check()
  assert.equal(action(g, list).server, target.server)
  g.corp.extraPoints = 0
  g.runner.extraPoints = 5
  g.check()
  assert.equal(action(g, list).server, target.server)
})

test('A charged Basalt Spire can replay one funded response, even from Archives', () => {
  const g = fixture()
  const spire = add(g, 'the_basalt_spire')
  g.addToScore(spire, 'corp')
  const risk = (grip: number, cash: number) =>
    responseRisk(context(g.project('runner'), 'hard', {}, { measured_response: 1 }), grip, cash, 4)
  spire.counters.agenda = 2
  g.corp.credits = 9
  assert.ok(risk(3, 8))
  assert.equal(risk(4, 8), false)
  assert.equal(risk(3, 16), false)
  g.corp.credits = 8
  assert.equal(risk(3, 8), false)
  add(g, 'measured_response', 'discard').faceup = true
  assert.ok(risk(3, 7))
  spire.counters.agenda = 0
  assert.equal(risk(3, 7), false)
})

test('Spend the last click to cover two possible hits plus a replay after success', () => {
  const g = fixture()
  add(g, 'hedge_fund')
  const spire = add(g, 'the_basalt_spire')
  g.addToScore(spire, 'corp')
  spire.counters.agenda = 1
  g.runner.extraPoints = 4
  g.check()
  play(g.makeRun('archives'))
  for (let n = 0; n < 3; n++) add(g, 'pinhole_threading')
  g.runner.credits = 18
  g.runner.clicks = 1
  put(g, 'debbie_downtown_moreira')
  assert.equal(action(g, { measured_response: 2 }).kind, 'draw')
  assert.notEqual(action(g, { measured_response: 1 }).kind, 'draw')
})

test('Sebastião keeps the fourth card when Eru’s last-click breach could turn on a response', () => {
  for (const copies of [0, 1]) {
    const g = fixture(undefined, 'sebastiao_souza_pessoa_activist_organizer')
    const eru = put(g, 'eru_ayase_pessoa')
    const connection = add(g, 'manuel_lattes_de_moura')
    for (let n = 0; n < 3; n++) add(g, 'pinhole_threading')
    g.runner.extraPoints = 3
    g.check()
    play(g.makeRun('archives'))
    g.runner.credits = 1
    g.runner.clicks = 1
    const opponent = { measured_response: copies, sacrifice_zone_expansion: 1 }
    const memory = { turn: g.turn, runCard: eru.id }
    use(g, eru, 'action', hardPilot(g, 'runner', opponent, memory))
    assert.equal(connection.zone, copies ? 'hand' : 'installed')
  }
})

test('Khusyuk allows time to clear a lethal pass tag before committing to R&D', () => {
  const g = fixture()
  rez(g, 'virtual_service_agent', 'rd')
  for (let i = 0; i < 3; i++) put(g, 'dzmz_optimizer')
  const search = add(g, 'khusyuk')
  add(g, 'pinhole_threading')
  add(g, 'pinhole_threading')
  g.runner.credits = 8
  const list = { virtual_service_agent: 1, end_of_the_line: 2 }
  g.runner.clicks = 1
  assert.notEqual(action(g, list).card, search.uid)
  assert.equal(action(g, { virtual_service_agent: 1 }).card, search.uid)
  g.runner.clicks = 2
  assert.equal(action(g, list).card, search.uid)
})

test('The Runner reserves a Public Trail escape only for a live, affordable follow-up', () => {
  const g = fixture()
  add(g, 'hedge_fund')
  const risk = (hand = 3, money = 7, list: Record<string, number> = kill) =>
    responseRisk(context(g.project('runner'), 'hard', {}, list), hand, money)
  g.corp.credits = 5
  assert.equal(risk(), false)
  g.corp.credits = 6
  assert.equal(risk(), true)
  assert.equal(risk(4), false)
  assert.equal(risk(3, 8), false)
  assert.equal(risk(3, 7, { public_trail: 2 }), false)
  assert.equal(risk(3, 7, { end_of_the_line: 2 }), false)
  const spent = add(g, 'end_of_the_line', 'discard')
  spent.faceup = true
  assert.equal(risk(), false)
})

test('Pay the last eight credits to avoid a lethal tag while the Corp can still act', () => {
  for (const clicks of [0, 2]) {
    const g = fixture()
    g.active = 'corp'
    g.runner.credits = 8
    g.runner.clicks = 0
    g.corp.clicks = clicks
    g.corp.credits = 3
    add(g, 'end_of_the_line')
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    const trail = add(g, 'public_trail', 'discard')
    trail.faceup = true
    play(registry[trail.id].play!(g, trail), pilot(g, 'runner', kill))
    assert.equal(g.runner.tags, clicks ? 0 : 1)
    assert.equal(g.runner.credits, clicks ? 0 : 8)
  }
})

test('Precision Design recovers the missing ice, then keeps its scoring operation through discard', () => {
  const g = fixture('haas_bioroid_precision_design')
  const own = { flood_the_market: 3, spin_doctor: 3, palisade: 3, send_a_message: 3, hedge_fund: 3 }
  const choose = pilot(g, 'corp', { sure_gamble: 3 }, own)
  g.active = 'corp'
  const agenda = put(g, 'project_ingatan', 'new')
  agenda.counters.advancement = 3
  const ice = add(g, 'palisade', 'discard')
  const tool = add(g, 'flood_the_market', 'discard')
  g.corp.clicks = 0
  play(g.score(agenda), choose)
  assert.equal(ice.zone, 'hand')
  g.move(tool, 'hand')
  const limit = g.handSize('corp')
  for (let i = 2; i <= limit; i++) add(g, 'hedge_fund')
  play(g['discardPhase']('corp'), choose)
  assert.equal(tool.zone, 'hand')
  assert.equal(g.corp.hand.length, limit)
})

test('A tag can remove the repeatable Archives route to an agenda in R&D', () => {
  const g = fixture()
  put(g, 'telework_contract')
  const eru = put(g, 'eru_ayase_pessoa')
  add(g, 'send_a_message', 'deck')
  g.active = 'corp'
  g.runner.tags = 1
  g.corp.credits = 4
  g.corp.clicks = 1
  g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
  const v = g.project('corp')
  v.decklist = { send_a_message: 1, hedge_fund: 8 }
  const move = () => decide(v, 'hard', {}, { telework_contract: 1, eru_ayase_pessoa: 1 }).action
  const chosen = move()
  assert.equal(chosen.kind, 'trash-resource')
  assert.equal(chosen.card, eru.uid)
  v.decklist = { hedge_fund: 9 }
  assert.notEqual(move().card, eru.uid)
})

test('Keep a future central payoff when forced to choose between it and replaceable income', () => {
  const g = fixture()
  g.runner.clicks = 0
  const dive = add(g, 'deep_dive')
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  play(g['discardPhase']('runner'), pilot(g, 'runner', { hedge_fund: 3 }))
  assert.equal(dive.zone, 'hand')
  assert.equal(g.runner.hand.length, 5)
})
