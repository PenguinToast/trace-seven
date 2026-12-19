import assert from 'node:assert/strict'
import test from 'node:test'
import { serverDefense } from '../../ai/corp/defense.ts'
import { observeDecision } from '../../ai/memory.ts'
import { cardAbilities } from '../../engine/actions.ts'
import { choose, type Memory } from '../../ai.ts'
import { add, fixture, play, put, rez, run } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function firstAction(m: ReturnType<typeof fixture>, credits: number, listed: string) {
  m.active = 'corp'
  m.corp.clicks = 2
  m.corp.credits = credits
  m.runner.credits = 6
  m['current'] = { side: 'corp', phase: 'action', options: [...m['basics']('corp')] }
  const v = m.project('corp')
  const key = choose(v, 'hard', {}, { [listed]: 1, sure_gamble: 8 })
  return v.actions.find(a => a.key === key)!
}

test('Hard chooses a first remote layer that survives visible ice removal', () => {
  for (const crew of [false, true]) {
    const m = fixture()
    rez(m, 'palisade', 'hq')
    rez(m, 'palisade', 'rd')
    const cheap = add(m, 'flyswatter')
    const strong = add(m, 'palisade')
    add(m, 'send_a_message')
    if (crew) put(m, 'arruaceiras_crew')
    const action = firstAction(m, 6, 'arruaceiras_crew')
    assert.equal(action.server, 'new')
    assert.equal(action.card, crew ? strong.uid : cheap.uid)
  }
})

test('A listed affordable breaker changes the choice between two stops without seeing the grip', () => {
  for (const breaker of ['unity', 'gauss']) {
    const m = fixture()
    rez(m, 'palisade', 'hq')
    rez(m, 'palisade', 'rd')
    const gate = add(m, 'afshar')
    const wall = add(m, 'palisade')
    add(m, 'send_a_message')
    for (let i = 0; i < 4; i++) add(m, 'sure_gamble')
    const action = firstAction(m, 6, breaker)
    assert.equal(action.server, 'new')
    assert.equal(action.card, breaker === 'unity' ? wall.uid : gate.uid)
  }
})

test('Hard reserves the visible rez surcharge before committing to install and advance', () => {
  for (const ward of [false, true]) {
    const m = fixture()
    const ice = put(m, 'palisade', 'new')
    const agenda = add(m, 'offworld_office')
    if (ward) put(m, 'fransofia_ward')
    // One advance this turn leaves three credits to rez Palisade.
    const action = firstAction(m, 4, 'fransofia_ward')
    assert.equal(action.card === agenda.uid && action.server === ice.server, !ward)
  }
})

test('A diversion can cost the Corp its next score even after the remote ice is paid for', () => {
  const m = fixture()
  const site = rez(m, 'palisade', 'new').server
  put(m, 'melies_city_luxury_line', site).counters.advancement = 2
  const ice = put(m, 'scatter_field', 'hq')
  add(m, 'send_a_message')
  m.corp.credits = 3
  run(m, ice)
  function defends() {
    const options = cardAbilities(m, 'corp', { phase: 'approach-ice', rez: true })
    const v = decisionView(m, { side: 'corp', phase: 'approach-ice', options })
    v.actions.push({ kind: 'continue', key: 'pass', label: 'Leave unrezzed' })
    return choose(v, 'hard', {}, { sure_gamble: 8 }) !== 'pass'
  }
  assert.ok(!defends())
  m.runner.extraPoints = m.goal - 3
  m.check()
  assert.ok(defends())
  m.runner.extraPoints = 0
  m.check()
  rez(m, 'nico_campaign', 'new')
  m.corp.credits = 3
  assert.ok(defends())
})

test('On the last run Hard can fund a central stop out of the unused remote ice reserve', () => {
  const m = fixture()
  const site = put(m, 'ballista', 'new').server
  put(m, 'superconducting_hub', site)
  const ice = put(m, 'maskirovka', 'hq')
  const prize = add(m, 'offworld_office')
  run(m, ice)
  m.corp.credits = 6
  m.runner.clicks = 0
  function defends(source?: string) {
    const options = cardAbilities(m, 'corp', { phase: 'approach-ice', rez: true })
    const v = decisionView(m, { side: 'corp', phase: 'approach-ice', options })
    if (source) v.runSource = { uid: 'event', id: source }
    v.actions.push({ kind: 'continue', key: 'pass', label: 'Leave unrezzed' })
    return choose(v, 'hard', {}, { cleaver: 1, sure_gamble: 8 }) !== 'pass'
  }
  assert.ok(defends()) // Three credits left for the score.
  m.corp.credits--
  assert.ok(!defends())
  m.corp.credits++
  m.runner.clicks++
  assert.ok(!defends()) // Another run could require Ballista.
  m.runner.extraPoints = m.goal - 2
  m.check()
  assert.ok(defends()) // Every HQ access wins.
  assert.ok(!defends('beatriz_friere_gonzalez')) // The breach is on R&D.
  m.runner.clicks--
  m.move(prize, 'discard')
  add(m, 'melies_city_luxury_line')
  assert.ok(!defends()) // Cannot spend a click to steal Méliès.
  add(m, 'offworld_office')
  put(m, 'cleaver')
  assert.ok(!defends()) // The Runner can break both subroutines.
})

test('A dormant asset can give up its ice for a score, but a working engine keeps its server', () => {
  for (const active of [false, true]) {
    const m = fixture()
    const site = rez(m, 'palisade', 'new').server
    if (active) rez(m, 'wage_workers', site)
    else put(m, 'wage_workers', site)
    const agenda = add(m, 'offworld_office')
    const a = firstAction(m, 10, 'unity')
    assert.equal(a.server === site && a.card === agenda.uid, !active)
  }
})

function runRemote(m: ReturnType<typeof fixture>, server: string, list: Record<string, number>) {
  const memory: Memory = {}, runner: Memory = {}
  play(m.makeRun(server), d => {
    const v = decisionView(m, d)
    const key = d.side === 'runner' ? choose(v, 'hard', runner) : choose(v, 'hard', memory, list)
    return v.actions.findIndex(a => a.key === key)
  })
}

test('Hard keeps the inner stop even when the Runner must pay the full outer rez price to break', () => {
  for (const credits of [3, 6]) {
    const m = fixture()
    const inner = put(m, 'afshar', 'new')
    const outer = put(m, 'palisade', inner.server)
    const agenda = put(m, 'off_the_books', inner.server)
    put(m, 'cleaver')
    m.runner.credits = 6
    m.corp.credits = credits
    runRemote(m, inner.server!, { cleaver: 1, sure_gamble: 8 })
    assert.equal(agenda.zone, 'installed')
    assert.equal(inner.rezzed, true)
    assert.equal(outer.rezzed, credits === 6)
  }
})

function defend(answer: string, bank = 3, discarded = false) {
  const m = fixture()
  const inner = put(m, 'afshar', 'new')
  const outer = put(m, 'palisade', inner.server)
  put(m, 'off_the_books', inner.server)
  put(m, 'gauss')
  put(m, 'self_modifying_code')
  const breaker = add(m, answer, 'deck')
  if (discarded) m.move(breaker, 'discard')
  m.runner.credits = 8
  m.corp.credits = bank
  runRemote(m, inner.server!, { self_modifying_code: 1, gauss: 1, [answer]: 1, sure_gamble: 8 })
  return [outer.rezzed, inner.rezzed]
}

test('Hard saves the last three credits for the unbreakable inner ice guarding an agenda', () => {
  assert.deepEqual(defend('cleaver'), [false, true])
  assert.deepEqual(defend('cleaver', 6), [true, true])
})

test('A listed, searchable decoder makes the inner stop unreliable', () => {
  assert.deepEqual(defend('unity'), [true, false])
  assert.deepEqual(defend('unity', 3, true), [false, true])
})

test('A forfeit is needed before rezzing ice and the resulting defense survives that payment', () => {
  for (const id of ['archer', 'enforcer_1_0']) {
    const m = fixture()
    const ice = put(m, id, 'new')
    const quote = () => {
      const x = observeDecision(m.project('corp'), 'hard', {}, { sure_gamble: 3 })
      return serverDefense(x, x.server(ice.server!)!, m.corp.credits)
    }
    const other = add(m, 'word_on_the_street')
    m.addToScore(other, 'corp')
    other.marks.noForfeit = 1
    assert.equal(quote().tax, 0)
    const agenda = add(m, 'hostile_takeover')
    m.addToScore(agenda, 'corp')
    assert.ok(quote().tax > 0)
    play(m.rez(ice))
    assert.equal(m.corp.scored.length, 1)
    assert.ok(quote().tax > 0)
  }
})

test('A harmonic payment needs a rezzed card even when the Corp can easily pay the credit cost', () => {
  const m = fixture()
  const other = put(m, 'pulse', 'rd')
  put(m, 'bloop', 'hq')
  const cover = () => {
    const x = observeDecision(m.project('corp'), 'hard', {}, { sure_gamble: 3 })
    return serverDefense(x, x.server('hq')!, m.corp.credits)
  }
  assert.equal(cover().tax, 0)
  play(m.rez(other))
  assert.ok(cover().tax > 0)
})
