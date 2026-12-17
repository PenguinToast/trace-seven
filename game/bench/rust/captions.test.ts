import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, decks } from '../../catalog.ts'
import { basics, windowAbilities } from '../../engine/actions.ts'
import { msg } from '../../engine/messages.ts'
import { decisionView } from '../../tests/ai/pilot.ts'
import { add, fixture, next, play, put, rez } from '../../tests/rulings/rigCases.ts'
import type { View } from '../../types.ts'
import { encode } from '../neural/encode2.ts'
import { captions } from './captions.ts'
import { enrich } from './live.ts'
import { compact } from './tensor.ts'

function project(v: View, previous?: number[]) {
  const deck = decks[v.side === 'corp' ? 'starter-runner' : 'starter-corp'].cards
  const row = compact(v, deck, previous)
  enrich(v, row, true)
  const before = structuredClone(row)
  captions(v, row)
  // This optional profile must keep the references, live previews,
  // previous action, and option ordinals byte-identical.
  before.state.splice(44, 2, ...row.state.slice(44, 46))
  before.actions.forEach((a, i) => a.splice(22, 2, ...row.actions[i].slice(22, 24)))
  assert.deepEqual(row, before)
  return { row, full: encode(v, deck, {}, previous) }
}

test('Corp actions reproduce v2 hashes for prices, titles, remote labels and scoring', () => {
  const g = fixture()
  g.active = 'corp'
  const agenda = put(g, 'offworld_office', 'new')
  agenda.counters.advancement = 4
  put(g, 'spin_doctor', 'new')
  add(g, 'ping')
  add(g, 'hedge_fund')
  const main = decisionView(g, { phase: 'action', side: 'corp', options: basics(g, 'corp', []) })
  const window = decisionView(g, { phase: 'response', side: 'corp', options: windowAbilities(g, 'corp', 'response') })
  const kinds = new Set<string>()
  for (const v of [main, window]) {
    const { row, full } = project(v)
    assert.deepEqual(row.state.slice(44, 46), full.state.slice(44, 46))
    for (const [i, a] of v.actions.entries()) {
      kinds.add(a.kind)
      const pair = row.actions[i].slice(22, 24)
      assert.deepEqual(pair, full.actions[i].slice(22, 24), a.label)
      if (a.label === 'Install Ping → HQ · 0₡') assert.deepEqual(pair, [-6, 27])
    }
  }
  for (const kind of ['play', 'score', 'advance', 'rez', 'credit', 'draw', 'purge'])
    assert.ok(kinds.has(kind), kind)
})

test('the Runner sees the live encounter pass caption and the previous action keeps its hash', () => {
  const g = fixture()
  rez(g, 'bran_1_0')
  put(g, 'cleaver')
  let seen = false
  play(g.makeRun('hq'), d => {
    const v = decisionView(g, d)
    if (v.side === 'runner' && v.phase === 'encounter-ice') {
      const { row, full } = project(v)
      assert.ok(row.board.some(b => b[1] === 24))
      const i = v.actions.findIndex(a => a.kind === 'continue')
      assert.ok(i >= 0)
      const pair = row.actions[i].slice(22, 24)
      assert.deepEqual(pair, full.actions[i].slice(22, 24))
      const prior = project(v, row.actions[i]).row.board.find(b => b[1] === 22)!
      assert.deepEqual(prior.slice(15, 17), pair)
      seen = true
    }
    return next(d)
  })
  assert.ok(seen)
})

test('caption features ignore unexposed prints, label text and private keys while preserving choices', () => {
  const g = fixture()
  const hidden = put(g, 'spin_doctor', 'new')
  const option = { kind: 'choice', label: 'Unknown', labelMessage: msg('Unknown') }
  const view = () => decisionView(g, {
    phase: 'choice', side: 'runner',
    options: [option, option, { ...option, mode: 'gain' }, { ...option, mode: 'draw' }],
  })
  const a = project(view()).row
  assert.deepEqual(a.actions.slice(0, 2).map(x => x.slice(21, 24)), [[1, 0, 0], [2, 0, 0]])
  assert.notDeepEqual(a.actions[2].slice(22, 24), a.actions[3].slice(22, 24))
  Object.assign(hidden, { id: 'offworld_office', card: cards.offworld_office })
  const changed = view()
  changed.actions.forEach((o, i) => {
    o.label = 'unrelated caption ' + i
    o.key = 'private:' + i
  })
  changed.prompt = 'unrelated question'
  assert.deepEqual(project(changed).row, a)
})
