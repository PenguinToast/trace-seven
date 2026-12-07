import assert from 'node:assert/strict'
import test from 'node:test'
import { agendaRisk, centralAccesses } from '../../ai/corp/agendaRisk.ts'
import type { View } from '../../types.ts'
import { add, fixture, put, run } from '../rulings/rigCases.ts'

const site = (v: View, id: string) => v.servers.find(s => s.id === id)!

function expectRisk(actual: ReturnType<typeof agendaRisk>, hit: number, win: number) {
  assert.ok(actual)
  assert.ok(Math.abs(actual.hit - hit) < 1e-10, `Expected hit ${hit}, got ${actual.hit}`)
  assert.ok(Math.abs(actual.win - win) < 1e-10, `Expected win ${win}, got ${actual.win}`)
}

test('HQ multiaccess can win on a pair of small agendas and cannot access a card twice', () => {
  const g = fixture()
  g.addToScore(add(g, 'send_a_message'), 'runner')
  g.check()
  add(g, 'offworld_office')
  add(g, 'greenmail')
  add(g, 'hedge_fund')
  add(g, 'hedge_fund')
  const v = g.project('corp')
  const hq = site(v, 'hq')
  assert.equal(v.runner.goal - v.runner.points, 3)
  expectRisk(agendaRisk(v, hq, 1), 1 / 2, 0)
  // Six equally likely pairs. Only the two operations miss, only the two agendas win.
  expectRisk(agendaRisk(v, hq, 2), 5 / 6, 1 / 6)
  expectRisk(agendaRisk(v, hq, 10), 1, 1)
  const cover = v.corp.hand.find(f => f.id === 'hedge_fund')!
  expectRisk(agendaRisk(v, hq, 2, cover), 1, 1 / 3)
  const agenda = v.corp.hand.find(f => f.id === 'offworld_office')!
  expectRisk(agendaRisk(v, hq, 2, agenda), 2 / 3, 0)
  expectRisk(agendaRisk(v, hq, 2), 5 / 6, 1 / 6)
})

test('R&D risk uses the starting list and known destinations, independent of the shuffled order', () => {
  const g = fixture()
  g.corp.deck.length = 0
  for (const id of ['greenmail', 'send_a_message', 'hedge_fund', 'hedge_fund']) add(g, id, 'deck')
  add(g, 'greenmail')
  add(g, 'offworld_office', 'discard')
  put(g, 'offworld_office', 'new')
  g.addToScore(add(g, 'greenmail'), 'corp')
  g.addToScore(add(g, 'send_a_message'), 'runner')
  g.check()
  const view = () => {
    const v = g.project('corp')
    assert.equal(v.corp.deckOrder, undefined)
    v.decklist = { greenmail: 3, send_a_message: 2, offworld_office: 2, hedge_fund: 2 }
    return v
  }
  const v = view()
  const rd = site(v, 'rd')
  // One remaining 3-pointer wins alone. The other agenda is worth one.
  expectRisk(agendaRisk(v, rd, 1), 1 / 2, 1 / 4)
  expectRisk(agendaRisk(v, rd, 2), 5 / 6, 1 / 2)
  g.corp.deck.reverse()
  const reversed = view()
  assert.deepEqual(agendaRisk(reversed, site(reversed, 'rd'), 2), agendaRisk(v, rd, 2))
  assert.equal(agendaRisk({ ...v, decklist: undefined }, rd, 2), undefined)
  add(g, 'palisade', 'deck')
  const extra = view()
  assert.equal(agendaRisk(extra, site(extra, 'rd'), 1), undefined)
})

test('Stack public access bonuses but count Conduit only when it starts the run', () => {
  const g = fixture(undefined, 'mercury_chrome_libertador')
  const conduit = put(g, 'conduit')
  conduit.counters.virus = 3
  put(g, 'the_twinning').counters.power = 3
  put(g, 'docklands_pass')
  const before = g.project('corp')
  // One basic access, Mercury and up to two from The Twinning on either central.
  assert.equal(centralAccesses(before, site(before, 'hq')), 5)
  assert.equal(centralAccesses(before, site(before, 'rd')), 7)
  const attack = run(g, undefined, 'rd')
  for (const source of [conduit, add(g, 'jailbreak')]) {
    attack.source = source
    attack.publicSource = { id: source.id, uid: source.uid }
    const v = g.project('corp')
    assert.equal(centralAccesses(v, site(v, 'rd')), source === conduit ? 7 : 5)
  }
})

test('Archives exposes all agendas, while each remote exposes only its own root', () => {
  const g = fixture()
  g.addToScore(add(g, 'send_a_message'), 'runner')
  g.check()
  add(g, 'greenmail', 'discard')
  add(g, 'offworld_office', 'discard')
  add(g, 'palisade', 'discard')
  const small = put(g, 'greenmail', 'new')
  const winning = put(g, 'send_a_message', 'new')
  const asset = put(g, 'nico_campaign', 'new')
  const v = g.project('corp')
  expectRisk(agendaRisk(v, site(v, 'archives'), 1), 1, 1)
  expectRisk(agendaRisk(v, site(v, small.server!), 3), 1, 0)
  expectRisk(agendaRisk(v, site(v, winning.server!), 1), 1, 1)
  expectRisk(agendaRisk(v, site(v, asset.server!), 1), 0, 0)
  expectRisk(agendaRisk(v, site(v, 'hq'), 2), 0, 0)
})
