import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import test from 'node:test'
import { cards, decks } from '../../catalog.ts'
import { basics, windowAbilities } from '../../engine/actions.ts'
import { msg } from '../../engine/messages.ts'
import { decisionView } from '../../tests/ai/pilot.ts'
import { add, fixture, next, play, put, rez } from '../../tests/rulings/rigCases.ts'
import type { View } from '../../types.ts'
import { captions } from './captions.ts'
import titles from './compact_titles.json' with { type: 'json' }
import { enrich } from './live.ts'
import { auditObservation, compact, policyObservation, RunHistory } from './tensor.ts'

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
  return row
}

test('the compact vocabulary covers every print and retains its historical spellings', () => {
  assert.deepEqual(Object.keys(titles), Object.keys(cards).sort())
  assert.equal(createHash('sha256').update(JSON.stringify(titles)).digest('hex'),
    '865f98fd16c2bef1a7bbbebb33f6cc5a73abac6a52f99d5737e53934d1cc29f1')
})

test('a display title change preserves compact 9 actions and the next compact 8 history row', () => {
  const profile = { live_ice: true, subroutines: true, captions: true, run_history: true,
    access_links: true, current_links: true }
  function observe(encode: typeof policyObservation) {
    const g = fixture()
    g.active = 'corp'
    const p = add(g, 'hedge_fund')
    const view = () => decisionView(g, { phase: 'action', side: 'corp', options: basics(g, 'corp', []) })
    const v = view(), i = v.actions.findIndex(a => a.kind === 'play' && a.id === p.id)
    assert.ok(i >= 0)
    const history = new RunHistory(), list = decks['starter-runner'].cards
    const current = encode(v, list, undefined, profile, history)
    assert.deepEqual(current.actions[i].slice(22, 24), [-23, 25])
    play(g.play(p))
    assert.equal(p.zone, 'discard')
    const following = encode(view(), list, current.historyActions![i], profile, history)
    assert.deepEqual(following.board.find(b => b[1] === 22)?.slice(15, 17), [-23, 25])
    return { current, following }
  }
  const baseline = observe(policyObservation)
  const original = cards.hedge_fund.title
  try {
    cards.hedge_fund.title = original + ' (revised)'
    assert.deepEqual(observe(policyObservation), baseline)
    assert.deepEqual(observe(auditObservation), baseline)
  } finally {
    cards.hedge_fund.title = original
  }
})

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
  // Recorded with the full v2 encoder at ab359510, before the switch
  // to semantic answer codes. No dependence on today's display strings.
  const legacy = [
    [[9, 20], [-5, 31], [-23, 25], [-6, 27], [1, 21], [-14, 24], [-17, -11], [14, 23], [-3, -24], [-2, 21], [-14, -22]],
    [[-21, 17], [22, -15]],
  ]
  for (const [index, v] of [main, window].entries()) {
    const row = project(v)
    assert.deepEqual(row.state.slice(44, 46), [-16, -16])
    assert.deepEqual(row.actions.map(a => a.slice(22, 24)), legacy[index])
    for (const a of v.actions) kinds.add(a.kind)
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
      const row = project(v)
      assert.ok(row.board.some(b => b[1] === 24))
      const i = v.actions.findIndex(a => a.kind === 'continue')
      assert.ok(i >= 0)
      const pair = row.actions[i].slice(22, 24)
      assert.deepEqual(pair, [17, 15])
      const prior = project(v, row.actions[i]).board.find(b => b[1] === 22)!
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
  const a = project(view())
  assert.deepEqual(a.actions.slice(0, 2).map(x => x.slice(21, 24)), [[1, 0, 0], [2, 0, 0]])
  assert.notDeepEqual(a.actions[2].slice(22, 24), a.actions[3].slice(22, 24))
  Object.assign(hidden, { id: 'offworld_office', card: cards.offworld_office })
  const changed = view()
  changed.actions.forEach((o, i) => {
    o.label = 'unrelated caption ' + i
    o.key = 'private:' + i
  })
  changed.prompt = 'unrelated question'
  assert.deepEqual(project(changed), a)
})
