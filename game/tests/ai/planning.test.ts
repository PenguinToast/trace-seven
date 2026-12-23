import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { agendaRisk } from '../../ai/corp/agendaRisk.ts'
import { scoringDefense } from '../../ai/corp/defense.ts'
import { agendaRoom, lethalScore } from '../../ai/corp/scoring.ts'
import { observeDecision, rememberAction } from '../../ai/memory.ts'
import { centralPrizes } from '../../ai/runner/prizes.ts'
import { scoreExposure } from '../../ai/runner/targets.ts'
import { placeOnDeck } from '../../engine/cards/shared/deck.ts'
import * as L from '../../engine/logMessages.ts'
import type { Action, Side } from '../../types.ts'
import { add, fixture, next, play, put, rez, use } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

type Game = ReturnType<typeof fixture>
type List = Record<string, number>

function menu(g: Game, side: Side = g.active) {
  return decisionView(g, { phase: 'action', side, options: [...g['basics'](side)] })
}

function turn(g: Game, list: List, memory: Memory = {}, own?: List) {
  const seat = g.active, actions: Action[] = []
  try {
    play(g['actionPhase'](seat, g[seat]), d => {
      if (d.side !== seat) return next(d)
      const v = decisionView(g, d)
      if (own) v.decklist = own
      const { action } = decide(v, 'hard', memory, list)
      if (v.phase === 'action') actions.push(action)
      return v.actions.indexOf(action)
    })
  } catch (error) {
    if (!g.winner) throw error
  }
  return actions
}

test('Stargate removes the intervening ice and follows both known R&D steals before the Corp draws', () => {
  const g = fixture()
  const gate = put(g, 'stargate')
  const list = { hedge_fund: 8, palisade: 1, send_a_message: 1, offworld_office: 1 }
  add(g, 'send_a_message', 'deck')
  const ice = add(g, 'palisade', 'deck')
  add(g, 'offworld_office', 'deck')
  g.goal = 7
  g.runner.extraPoints = 3
  g.check()
  const m: Memory = {}
  use(g, gate, 'action', hardPilot(g, 'runner', list, m))
  assert.equal(ice.zone, 'discard')
  // Save at the choice, then process the trash on resuming.
  const saved: Memory = JSON.parse(JSON.stringify(m))
  const moves = turn(g, list, saved)
  assert.deepEqual(moves.map(a => a.server), ['rd', 'rd'])
  assert.equal(g.winner, 'runner')
  assert.equal(g.runner.points, 8)
})

test('Cataloguer orders a winning agenda then spends the last counter to breach without another encounter', () => {
  const g = fixture()
  const hardware = put(g, 'cataloguer')
  const list = { hedge_fund: 9, offworld_office: 1, palisade: 1 }
  add(g, 'offworld_office', 'deck')
  add(g, 'hedge_fund', 'deck')
  g.runner.extraPoints = g.goal - 2
  g.runner.clicks = 1
  g.check()
  const m: Memory = {}
  play(g.makeRun('rd'), hardPilot(g, 'runner', list, m))
  assert.equal(hardware.counters.power, 1)
  assert.equal(g.corp.deck[0].id, 'offworld_office')
  rez(g, 'palisade', 'rd')
  const moves = turn(g, list, m)
  assert.equal(moves[0].id, 'cataloguer')
  assert.equal(g.winner, 'runner')
})

test('An Archives win can require a credit, a breaker tutor, an install and a program trash', () => {
  const g = fixture()
  rez(g, 'palisade', 'archives')
  rez(g, 'maskirovka', 'archives')
  const prize = add(g, 'sds_drone_deployment', 'discard')
  prize.faceup = true
  add(g, 'begemot', 'deck')
  add(g, 'unity', 'deck')
  add(g, 'mutual_favor')
  add(g, 'stargate')
  g.goal = 7
  g.runner.extraPoints = 4
  g.runner.credits = 6
  g.check()
  const own = { sure_gamble: 8, begemot: 1, unity: 1, mutual_favor: 1, stargate: 1 }
  const moves = turn(g, { sds_drone_deployment: 1, maskirovka: 1, palisade: 1 }, {}, own)
  assert.deepEqual(moves.map(a => a.id ?? a.server ?? a.kind), ['credit', 'mutual_favor', 'begemot', 'archives'])
  assert.equal(g.winner, 'runner')
})

test('A known blocker costs a trash and another run, and each agenda requires its own payment', () => {
  const g = fixture(), list = { bellona: 2, spin_doctor: 1 }
  g.runner.extraPoints = 1
  g.check()
  const x = observeDecision(menu(g), 'hard', {}, list)
  const site = x.server('rd')!
  const line = (cash: number, clicks: number, runCredits = 0) => centralPrizes(
    { ...x, rd: ['bellona', 'spin_doctor', 'bellona'] }, site, '',
    { hand: 3, credits: cash, clicks, runCredits, afterRun: 0 })
  assert.equal(line(12, 2)?.prize, 6)
  assert.equal(line(11, 2)?.prize, 3)
  assert.equal(line(12, 1)?.prize, 3)
  assert.equal(line(0, 2, 12)?.prize, 3)
})

test('An indexed R&D access moves to HQ on the Corp draw and expires on a hidden install', () => {
  const g = fixture(), list = { palisade: 1, hedge_fund: 8 }
  const ice = add(g, 'palisade', 'deck')
  const memory: Memory = {}
  play(g.makeRun('rd'), hardPilot(g, 'runner', list, memory))
  const read = () => observeDecision(menu(g, 'runner'), 'hard', memory, list)
  assert.deepEqual(read().rd, ['palisade'])
  assert.deepEqual(observeDecision(menu(g, 'corp'), 'hard', {}, { sure_gamble: 8 }).rd, [])
  play(g.draw('corp', 1))
  const held = read()
  assert.deepEqual(held.rd, [])
  assert.deepEqual(held.opponent?.held, ['palisade'])
  play(g.install(ice, 'hq', Infinity))
  assert.ok(!read().opponent?.held?.length)
  play(g.makeRun('rd'), hardPilot(g, 'runner', list, memory))
  assert.deepEqual(read().rd, ['hedge_fund'])
  g.shuffle('corp')
  assert.deepEqual(read().rd, [])
  assert.deepEqual(read().rd, [])
})

test('A turn-start reveal only proves the mandatory draw if the Corp cannot privately reorder R&D', () => {
  for (const reorder of [false, true]) {
    const g = fixture()
    g.active = 'corp'
    rez(g, 'public_health_portal', 'new')
    const asset = reorder ? rez(g, 'federal_fundraising', 'new') : undefined
    add(g, 'offworld_office', 'deck')
    play(g['beginTurn']('corp', g.corp), d => {
      if (d.side !== 'corp' || d.phase !== 'choice') return next(d)
      const { actions } = decisionView(g, d)
      const i = actions.findIndex(a => a.id === 'public_health_portal' || a.id === 'hedge_fund' ||
        a.answer === (a.pickPurpose !== 'draw'))
      return i < 0 ? next(d) : i
    })
    // The Corp can install over the asset before the Runner gets a menu.
    if (asset) play(g.trash(asset))
    const list = { hedge_fund: 8, offworld_office: 1, public_health_portal: 1, federal_fundraising: 1 }
    const x = observeDecision(menu(g, 'runner'), 'hard', {}, list)
    assert.deepEqual(x.opponent?.held ?? [], reorder ? [] : ['offworld_office'])
    assert.equal(g.corp.hand[0].id, reorder ? 'hedge_fund' : 'offworld_office')
  }
})

test('A breaker seen in grip opens a scoring server until the Runner loses that card', () => {
  const g = fixture()
  g.active = 'corp'
  const site = rez(g, 'palisade', 'new').server!
  const breaker = add(g, 'cleaver')
  const m: Memory = {}, list = { sure_gamble: 8, cleaver: 1 }
  const stopped = () => {
    const x = observeDecision(menu(g), 'hard', m, list)
    return scoringDefense(x, x.server(site)!, 5).stop
  }
  assert.equal(stopped(), true)
  g.revealCards('runner', [breaker])
  assert.equal(stopped(), false)
  assert.deepEqual(m.revealed?.hand, ['cleaver'])
  play(g.damage(1, 'net', g.corp.identity))
  assert.equal(stopped(), true)
  assert.ok(!m.revealed?.hand)
})

test('A revealed transfer identifies only the known grip card across an intervening bookkeeping event', () => {
  const g = fixture()
  g.active = 'corp'
  const breaker = add(g, 'cleaver', 'deck')
  const hidden = add(g, 'swift', 'deck')
  g.revealCards('runner', [breaker])
  g.log(L.runner(L.msg('Pass priority')))
  g.move(breaker, 'hand')
  g.move(hidden, 'hand')
  const seat = menu(g)
  const events = seat.events!
  const transfer = events.find(e => e.kind === 'transfer' && e.revealed)
  assert.ok(transfer?.kind === 'transfer' && transfer.revealEvent)
  assert.equal(transfer.handUid, undefined)
  const index = events.indexOf(transfer)
  // Give the intervening caption a typed receipt in the recorded view.
  const recorded = { ...seat, eventCount: seat.eventCount! + 1,
    events: events.toSpliced(index, 0, { kind: 'effect', type: 'system', at: transfer.at }) }
  const legacy = { ...seat, eventCount: undefined,
    events: events.with(index, { ...transfer, revealEvent: undefined }) }
  const list = { cleaver: 1, swift: 1, sure_gamble: 8 }
  const stable = { ...recorded, events: recorded.events.map((e, i) => ({
    ...e, eventId: 'opaqueEventID_' + i, ...(e === transfer && { revealEvent: 'opaqueEventID_' + (index - 1) }),
  })) }
  for (const view of [recorded, legacy, stable]) {
    assert.ok(view.runner.hand.every(card => !card.id))
    assert.deepEqual(observeDecision(view, 'hard', {}, list).opponent?.held, ['cleaver'])
  }
  for (const view of [recorded, stable]) {
    const clipped = { ...view, events: view.events.slice(index) }
    assert.deepEqual(observeDecision(clipped, 'hard', {}, list).opponent?.held ?? [], [])
  }
})

test('A filtered private look remembers skipped operations without giving the Runner that information', () => {
  const g = fixture('epiphany_analytica_nations_undivided')
  g.active = 'corp'
  g.corp.identity.counters.power = 3
  add(g, 'ping', 'deck')
  add(g, 'hedge_fund', 'deck')
  const memory: Memory = {}, list = { sure_gamble: 8 }
  use(g, g.corp.identity, 'action', d => {
    const v = decisionView(g, d)
    delete v.logMessages
    const x = observeDecision(v, 'hard', memory, list)
    assert.deepEqual(x.rd, ['hedge_fund', 'ping', 'hedge_fund'])
    const decline = v.actions.find(a => a.mode === 'decline')!
    rememberAction(x, decline, memory)
    return v.actions.indexOf(decline)
  })
  const seen = observeDecision(menu(g), 'hard', memory, list)
  assert.deepEqual(seen.rd, ['hedge_fund', 'ping', 'hedge_fund'])
  assert.equal(memory.revealed?.declined, g.turn)
  const runner = observeDecision(menu(g, 'runner'), 'hard', {}, { ping: 1, hedge_fund: 9 })
  assert.deepEqual(runner.rd, [])
  play(g.draw('corp', 1))
  const coverage = rez(g, 'balanced_coverage', 'new')
  const before = g.corp.credits
  play(g.abilitiesOf(coverage).on!.turnStart!(g, coverage), hardPilot(g, 'corp', list, memory))
  assert.equal(g.corp.credits, before + 2)
  // Moving a card within R&D changes no pile size and names no print.
  assert.equal(observeDecision(menu(g), 'hard', memory, list).rd?.[0], 'ping')
  placeOnDeck(g, g.corp.deck[0], 'bottom')
  const reordered = menu(g)
  delete reordered.logMessages
  assert.deepEqual(observeDecision(reordered, 'hard', memory, list).rd, [])
})

test('A remembered damage operation is worth drawing with exactly enough clicks to fund and play it', () => {
  const g = fixture('epiphany_analytica_nations_undivided')
  g.active = 'corp'
  g.runner.tags = 1
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  add(g, 'ping', 'deck')
  add(g, 'end_of_the_line', 'deck')
  g.corp.identity.counters.power = 2
  const list = { sure_gamble: 11 }, m: Memory = {}
  use(g, g.corp.identity, 'action', d => {
    const v = decisionView(g, d)
    const x = observeDecision(v, 'hard', m, list)
    const decline = v.actions.find(t => t.mode === 'decline')!
    rememberAction(x, decline, m)
    return v.actions.indexOf(decline)
  })
  g.corp.credits = 2
  g.corp.clicks = 3
  const moves = turn(g, list, m)
  assert.deepEqual(moves.map(a => a.id ?? a.kind), ['draw', 'credit', 'end_of_the_line'])
  assert.equal(g.winner, 'corp')
})

test('An optional draw accounts for the mandatory draw and leaves cover above a known winning agenda', () => {
  const g = fixture('epiphany_analytica_nations_undivided')
  g.active = 'corp'
  g.runner.extraPoints = 5
  g.check()
  add(g, 'offworld_office', 'deck')
  add(g, 'ping', 'deck')
  add(g, 'hedge_fund', 'deck')
  const campaign = rez(g, 'csr_campaign', 'new')
  const list = { sure_gamble: 8 }, memory: Memory = {}
  g.corp.identity.counters.power = 3
  use(g, g.corp.identity, 'action', d => {
    const v = decisionView(g, d)
    const x = observeDecision(v, 'hard', memory, list)
    const decline = v.actions.find(t => t.mode === 'decline')!
    rememberAction(x, decline, memory)
    return v.actions.indexOf(decline)
  })
  play(g.abilitiesOf(campaign).on!.turnStart!(g, campaign), hardPilot(g, 'corp', list, memory))
  play(g.draw('corp', 1))
  assert.deepEqual(observeDecision(menu(g), 'hard', memory, list).rd, ['ping', 'offworld_office'])
})

test('R&D gaps are sampled without replacement, excluding known cards below the access window', () => {
  const g = fixture()
  g.active = 'corp'
  g.runner.extraPoints = 3
  g.check()
  const v = menu(g), s = v.servers.find(s => s.id === 'rd')!
  v.decklist = { hedge_fund: 6, offworld_office: 2 }
  const odds = (top: string[]) => agendaRisk(v, s, 2, undefined, undefined, top)
  assert.equal(odds(['offworld_office', '', 'offworld_office'])?.win, 0)
  assert.equal(odds(['offworld_office', 'offworld_office'])?.win, 1)
  assert.ok(Math.abs(odds(['offworld_office'])!.win - 1 / 7) < 1e-9)
})

test('With enough damage cover, fund the breaker before digging for more cards', () => {
  const g = fixture()
  rez(g, 'ice_wall', 'rd')
  g.runner.credits = 5
  g.runner.clicks = 3
  add(g, 'femme_fatale')
  add(g, 'corroder')
  add(g, 'sure_gamble')
  assert.equal(decide(menu(g), 'hard', {}, { hedge_fund: 8, ice_wall: 1 }).action.id, 'sure_gamble')
})

test('Draw before a flexible income play on either side, while preserving first-action income', () => {
  for (const id of ['hedge_fund', 'sure_gamble', 'petty_cash']) {
    const g = fixture()
    const card = add(g, id), seat = g.active = card.owner
    g[seat].credits = 5
    g[seat].clicks = 3
    const list: List = seat === 'corp' ? { sure_gamble: 8 } : { hedge_fund: 8 }
    const { action } = decide(menu(g), 'hard', {}, list)
    assert.equal(action.kind, id === 'petty_cash' ? 'play' : 'draw', id)
  }
})

test('Reprice competing ice installs to see the third-click draw from an overfull HQ', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.credits = 5
  for (const id of ['flyswatter', 'tranquility_home_grid', 'event_horizon', 'event_horizon', 'maskirovka', 'afshar'])
    add(g, id)
  const { action } = decide(menu(g), 'hard', {}, { sure_gamble: 8 })
  assert.equal(action.kind, 'draw')
})

test('Use a free refill while the Corp can still play the new cards, and hold the recycle against milling', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 2
  const doctor = put(g, 'spin_doctor', 'new')
  add(g, 'palisade')
  add(g, 'offworld_office', 'discard')
  const list = { sure_gamble: 7, stargate: 1 }, memory: Memory = {}
  const [first] = turn(g, list, memory)
  assert.equal(first.kind, 'rez')
  assert.equal(first.card, doctor.uid)
  assert.equal(doctor.zone, 'installed')
  assert.equal(doctor.rezzed, true)
  g.active = 'runner'
  play(g.makeRun('archives'), hardPilot(g, 'corp', list, memory))
  assert.ok(!g.corp.discard.some(f => f.id === 'offworld_office'))
  assert.equal(g.runner.points, 0)
})

test('Install the draw amplifier before taking the first basic draw', () => {
  const g = fixture()
  add(g, 'verbal_plasticity')
  add(g, 'cleaver')
  add(g, 'carmen')
  const list = { hedge_fund: 8 }
  const { action } = decide(menu(g), 'hard', {}, list)
  assert.equal(action.id, 'verbal_plasticity')
})

test('Clear an existing lethal tag before banking to avoid a new one', () => {
  const g = fixture()
  g.runner.core = 3
  g.runner.clicks = g.runner.tags = 1
  g.runner.credits = 7
  g.corp.credits = 8
  add(g, 'end_of_the_line')
  add(g, 'carmen')
  add(g, 'begemot')
  const list = { hedge_fund: 8, end_of_the_line: 1, public_trail: 1 }
  const x = decide(menu(g), 'hard', { turn: g.turn, success: true }, list)
  assert.equal(x.action.kind, 'remove-tag')
})

test('Azef needs a sacrifice and only surviving first-agenda assets add damage', () => {
  const g = fixture()
  const prize = put(g, 'azef_protocol', 'new')
  prize.faceup = true
  prize.counters.advancement = 2
  add(g, 'sure_gamble')
  add(g, 'sure_gamble')
  const list = { azef_protocol: 1, phat_gioan_baotixita: 1, palisade: 2 }
  const need = () => scoreExposure(observeDecision(menu(g), 'hard', {}, list)).clean
  const lethal = () => {
    const x = observeDecision(menu(g, 'corp'), 'hard', {}, { sure_gamble: 8 })
    return lethalScore(x, x.face(prize.uid)!, 5)
  }
  assert.equal(need(), 0)
  assert.equal(lethal(), false)
  const asset = rez(g, 'phat_gioan_baotixita', 'new')
  asset.counters.power = 2
  assert.equal(need(), 2)
  assert.equal(lethal(), false)
  rez(g, 'palisade', prize.server)
  assert.equal(need(), 5)
  assert.equal(lethal(), true)
  assert.equal(decide(menu(g), 'hard', {}, list).action.server, asset.server)
  rez(g, 'palisade', asset.server)
  assert.equal(decide(menu(g), 'hard', {}, list).action.kind, 'draw')
})

test('Pay a gate in credits when losing two clicks would forfeit the winning steal', () => {
  const g = fixture()
  const gate = rez(g, 'manegarm_skunkworks', 'new')
  const prize = put(g, 'melies_city_luxury_line', gate.server!)
  prize.faceup = true
  g.runner.clicks = 3
  g.runner.credits = 5
  g.runner.extraPoints = g.goal - 3
  g.check()
  const actions = turn(g, { manegarm_skunkworks: 1, melies_city_luxury_line: 1, hedge_fund: 8 })
  assert.equal(actions[0].server, gate.server)
  assert.equal(g.winner, 'runner')
})

test('Two passes through click-breakable ice can protect a click-cost agenda until a breaker appears', () => {
  const g = fixture('leo_construction_labor_solutions')
  g.active = 'corp'
  g.corp.clicks = 3
  const site = rez(g, 'bran_1_0', 'new').server!
  const f = add(g, 'melies_city_luxury_line')
  g.runner.extraPoints = g.goal - 3
  g.check()
  const room = () => {
    const x = observeDecision(menu(g), 'hard', {}, { cleaver: 1, sure_gamble: 8 })
    return agendaRoom(x, x.server(site)!, x.face(f.uid)!).score
  }
  // Two runs, two end-the-run subs and a steal need five clicks.
  assert.ok(room() > 0)
  put(g, 'cleaver')
  assert.ok(room() < 0)
})

test('Keep cards in grip through an incidental central trash against a damage identity', () => {
  const g = fixture('thule_subsea_safety_below')
  put(g, 'carnivore')
  add(g, 'sure_gamble')
  add(g, 'sure_gamble')
  g.runner.clicks = 0
  const list = { hedge_fund: 8, offworld_office: 1 }
  play(g.makeRun('rd'), hardPilot(g, 'runner', list))
  assert.equal(g.runner.hand.length, 2)
  assert.equal(g.corp.deck.length, 8)
})
