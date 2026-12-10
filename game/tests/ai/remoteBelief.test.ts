import test from 'node:test'
import assert from 'node:assert/strict'
import { cards, decks } from '../../catalog.ts'
import { add, fixture, play, put, rez, run } from '../rulings/rigCases.ts'
import { context } from '../../ai/context.ts'
import { features, observe, openFeatures, probability } from '../../ai/remoteBelief.ts'
import { hardPilot } from './pilot.ts'

test('Swapping an unseen agenda for an ambush or renaming handles cannot change the Runner belief', () => {
  const g = fixture()
  const t = put(g, 'offworld_office', 'new')
  const v = g.project('runner')
  const server = v.servers.at(-1)!
  const x = features(v, server, observe(v))
  assert.ok(!server.root[0].id)
  assert.deepEqual(v.decklist, decks['starter-runner'].cards)
  assert.ok(!v.corp.deckOrder)
  assert.ok(!g.frame().runner.decklist)
  t.id = 'urtica_cipher'
  t.card = cards[t.id]
  t.uid = 'different-opaque-handle'
  const w = g.project('runner')
  assert.deepEqual(features(w, w.servers.at(-1)!, observe(w)), x)
  assert.throws(() => features(g.project('corp'), server))
  const p = probability(x)
  assert.ok(p > 0 && p < 1)
})

test('A new facedown install loses the old observation age even when it reuses the same server', () => {
  const g = fixture()
  const a = put(g, 'nico_campaign', 'new')
  const before = observe(g.project('runner'))
  g.turn += 3
  const m = g.project('runner')
  assert.equal(observe(m, before)[a.uid], 1)
  const old = a.uid
  const replacement = put(g, 'offworld_office', 'remote1')
  const v = g.project('runner'),
    seen = observe(v, before)
  assert.equal(seen[old], undefined)
  assert.equal(seen[replacement.uid], v.turn)
})

test('Only the open-list Runner counts unseen alternatives to an agenda, independent of hidden locations', () => {
  const g = fixture()
  const target = put(g, 'offworld_office', 'new')
  const list = { offworld_office: 2, urtica_cipher: 1, nico_campaign: 1, manegarm_skunkworks: 1 }
  function read() {
    const v = g.project('runner')
    const s = v.servers[3]
    const x = context(v, 'hard', {}, list)
    const input = openFeatures(v, s, undefined, x.opponent)
    assert.equal(x.agendaProbability(s), probability(input))
    const board = features(v, s)
    for (const other of [context(v, 'hard', {}), context(v, 'medium', {}, list), context(v, 'hard', {}, list, false)])
      assert.equal(other.agendaProbability(s), probability(board))
    return input
  }
  const before = read()
  assert.deepEqual(before.slice(-6, -2), [2 / 5, 2 / 5, 1 / 5, 1 / 5])
  target.id = 'urtica_cipher'
  target.card = cards[target.id]
  target.uid = 'a-new-handle'
  assert.deepEqual(read(), before)
  rez(g, 'nico_campaign', 'new')
  assert.deepEqual(read().slice(-6, -2), [2 / 4, 1 / 4, 1 / 4, 1 / 4])
})

test('Use the last click on an unadvanced remote once every asset and upgrade is accounted for', () => {
  const g = fixture()
  const prize = put(g, 'above_the_law', 'new')
  const asset = add(g, 'nico_campaign', 'discard')
  const upgrade = add(g, 'manegarm_skunkworks', 'discard')
  add(g, 'sure_gamble')
  g.runner.credits = 5
  g.runner.clicks = 1
  const list = { above_the_law: 1, send_a_message: 1, nico_campaign: 1, manegarm_skunkworks: 1, hedge_fund: 8 }
  function belief() {
    const x = context(g.project('runner'), 'hard', {}, list)
    const s = x.server(prize.server)!
    assert.ok(!s.root[0].id)
    return x.agendaProbability(s)
  }
  asset.faceup = true
  upgrade.faceup = false
  assert.ok(belief() < 1)
  asset.faceup = false
  upgrade.faceup = true
  assert.ok(belief() < 1)
  asset.faceup = true
  assert.equal(belief(), 1)

  const choose = hardPilot(g, 'runner', list)
  const options = [...g['basics']('runner')]
  const attack = options[choose({ phase: 'action', side: 'runner', options })]
  assert.equal(attack.server, prize.server)
  play(attack.exec!(), choose)
  assert.ok(g.runner.scored.includes(prize))
})

test('After stealing from HQ, Hermes removes the last ice for a second run or denies the score outright', () => {
  for (const clicks of [1, 0]) {
    const g = fixture()
    put(g, 'hermes')
    put(g, 'palisade', 'rd')
    const wall = put(g, 'palisade', 'new')
    const agenda = put(g, 'offworld_office', wall.server)
    agenda.counters.advancement = 1
    add(g, 'offworld_office')
    g.runner.clicks = clicks
    const pilot = hardPilot(g, 'runner', { palisade: 2, offworld_office: 2, hedge_fund: 8 })
    run(g)
    play(g.breach('hq'), pilot)
    if (!clicks) {
      assert.equal(agenda.zone, 'hand')
      assert.ok(!agenda.counters.advancement)
      continue
    }
    assert.equal(wall.zone, 'hand')
    g.run = undefined
    const options = [...g['basics']('runner')]
    const attack = options[pilot({ phase: 'action', side: 'runner', options })]
    assert.equal(attack.server, agenda.server)
    play(attack.exec!(), pilot)
    assert.ok(g.runner.scored.includes(agenda))
  }
})
