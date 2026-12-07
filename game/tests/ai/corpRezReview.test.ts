import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'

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

function runRemote(m: ReturnType<typeof fixture>, server: string, list: Record<string, number>) {
  const memory: Memory = {}, runner: Memory = {}
  play(m.makeRun(server), d => {
    const saved = m['current']
    m['current'] = d
    const v = m.project(d.side)
    m['current'] = saved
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
