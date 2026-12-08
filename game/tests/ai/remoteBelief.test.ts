import test from 'node:test'
import assert from 'node:assert/strict'
import { cards, decks } from '../../catalog.ts'
import { fixture, put, rez } from '../rulings/rigCases.ts'
import { context } from '../../ai/context.ts'
import { features, observe, openFeatures, probability } from '../../ai/remoteBelief.ts'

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
