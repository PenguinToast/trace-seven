import test from 'node:test'
import assert from 'node:assert/strict'
import { reopen } from './restore.ts'
import { pricedChoice, wireTerms } from '../../engine/choices.ts'

import type { Match } from '../../engine.ts'
import type { Piece } from '../../engine/api.ts'
import { fixture, start, step, live, install, add } from '../rulings/corpRulingsHelpers.ts'

// Use the actual action keys. Two abilities on the same asset must still
// resolve independently when they are available in the very same window.
function take(g: Match, name: RegExp | Piece | string, source?: Piece) {
  const view = g.project('corp')
  const a = view.actions.find(
    a =>
      (!source || (a.card === source.uid && a.kind === 'ability')) &&
      (name instanceof RegExp ? name.test(a.label) : typeof name === 'string' ? a.label === name : a.card === name.uid),
  )
  assert.ok(a, view.actions.map(a => a.label).join(' / '))
  g.apply('corp', a.key)
}

for (const version of [4, 5])
  test('Jackson can draw, then recycle an archived agenda (pool ' + version + ')', () => {
    const g = fixture(),
      jackson = live(g, 'jackson_howard')
    Object.assign(g, { cardPoolVersion: version })
    const a = add(g, 'hostile_takeover', 'discard')
    start(g)
    const drawn = g.corp.deck.slice(0, 2)
    take(g, /Draw/, jackson)
    assert.ok(drawn.every(card => g.corp.hand.includes(card)))
    take(g, /Shuffle/, jackson)
    take(g, a)
    assert.equal(g.corp.clicks, 2)
    assert.equal(jackson.zone, 'other')
    assert.ok(g.corp.deck.includes(a))
  })

test('Shannon draws from the bottom or trashes herself to put an archived agenda there', () => {
  const g = fixture(),
    shannon = live(g, 'shannon_claire'),
    a = add(g, 'hostile_takeover', 'discard')
  start(g)
  const bottom = g.corp.deck.at(-1)!
  const rest = g.corp.deck.slice(0, -1)
  take(g, /Draw/, shannon)
  assert.ok(g.corp.hand.includes(bottom))
  take(g, /Trash/, shannon)
  take(g, 'Archives')
  assert.equal(g.corp.clicks, 2)
  assert.equal(shannon.zone, 'discard')
  assert.deepEqual(g.corp.deck, [...rest, a])
})

test('Mark Yale spends a counter for 2 plus his 1-credit trigger, or trashes himself for 2', () => {
  const g = fixture(),
    yale = live(g, 'mark_yale'),
    a = add(g, 'project_atlas')
  g.addToScore(a, 'corp')
  a.counters.agenda = 2
  start(g)
  take(g, /agenda counter/, yale)
  assert.equal(a.counters.agenda, 1)
  assert.equal(g.corp.credits, 8)
  take(g, /Trash/, yale)
  assert.equal(g.corp.credits, 10)
  assert.equal(yale.zone, 'discard')
  assert.equal(a.counters.agenda, 1)
})

test('Sealed Vault distinguishes the deposit fee, click withdrawal and partial cash-out', () => {
  const g = fixture(),
    vault = live(g, 'sealed_vault')
  g.corp.credits = 10
  start(g)
  take(g, /Place/, vault)
  take(g, '7')
  assert.equal(g.corp.credits, 2)
  take(g, /click/, vault)
  take(g, '2')
  assert.equal(g.corp.credits, 4)
  assert.equal(vault.counters.credit, 5)
  take(g, /Trash/, vault)
  take(g, '4')
  assert.equal(g.corp.clicks, 2)
  assert.equal(g.corp.credits, 8)
  assert.equal(vault.zone, 'discard')
})

test('IT Department can store power or use it to boost ice, including the counter spent', () => {
  const g = fixture(),
    it = live(g, 'it_department'),
    ice = live(g, 'ice_wall', 'rd')
  it.counters.power = 1
  start(g)
  const initial = g.strength(ice)
  take(g, /Add/, it)
  take(g, /boost/, it)
  assert.equal(g.corp.clicks, 2)
  assert.equal(it.counters.power, 1)
  assert.equal(g.strength(ice), initial + 2)
  take(g, /Add/, it)
  assert.equal(g.strength(ice), initial + 3)
})

test('MCA can accumulate once to cost the Runner a click or spend three counters for four clicks', () => {
  const g = fixture(),
    mca = live(g, 'mca_austerity_policy')
  mca.counters.power = 3
  start(g)
  take(g, /Power counters/, mca)
  assert.equal(mca.counters.power, 4)
  assert.equal(g.project('corp').actions.filter(a => a.card === mca.uid && a.kind === 'ability').length, 1)
  take(g, /Gain 4/, mca)
  assert.equal(g.corp.clicks, 5)
  assert.equal(mca.zone, 'discard')
  for (let i = 0; i < 5; i++) step(g, 'credit')
  step(g, 'end-turn')
  while (g.project('runner').phase !== 'action') {
    const v = g.project(g.actingSeat)
    g.apply(v.side, v.actions[0].key)
  }
  assert.equal(g.runner.clicks, 3)
})

test('NGO Front can pay either cost after its second advancement', () => {
  for (const amount of [5, 8]) {
    const g = fixture(),
      ngo = install(g, 'ngo_front', 'new')
    start(g)
    step(g, 'advance', ngo)
    step(g, 'rez', ngo)
    assert.ok(!g.project('corp').actions.some(a => a.card === ngo.uid && /Gain 8/.test(a.label)))
    step(g, 'advance', ngo)
    const before = g.corp.credits
    take(g, new RegExp('Gain ' + amount), ngo)
    assert.equal(ngo.zone, 'discard')
    assert.equal(g.corp.clicks, 1)
    assert.equal(g.corp.credits, before + amount)
  }
})

test('Shell Corporation offers each mode separately with a shared once per turn limit', () => {
  for (const load of [true, false]) {
    const g = fixture(),
      shell = live(g, 'shell_corporation', 'rd')
    shell.counters.credit = 6
    start(g)
    const before = g.corp.credits
    take(g, load ? /Place/ : /Take/, shell)
    assert.equal(shell.counters.credit || 0, load ? 9 : 0)
    assert.equal(g.corp.credits, load ? before : before + 6)
    assert.equal(g.corp.clicks, 2)
    assert.ok(!g.project('corp').actions.some(a => a.card === shell.uid))
  }
})

test('A pool 4 save replays a previously unambiguous signed MCA cash-out', () => {
  let g = fixture()
  Object.assign(g, { cardPoolVersion: 4 })
  const p = live(g, 'mca_austerity_policy')
  p.counters.power = 2
  start(g)
  take(g, /Power counters/, p)
  // The first mode is exhausted. Old menus signed this sole ability
  // without a choice value. Restore before submitting the old answer.
  const v = g.project('corp'),
    old = { kind: 'ability' as const, id: p.id, card: p.uid, label: '', labelMessage: { key: '' } }
  const id = pricedChoice({ side: 'corp', phase: 'action', window: 'response', options: [] }, old)
  const token = g.signChoice('offer', [id, wireTerms(old), undefined])
  const key = v.actions[0].key.split('.')[0] + '.' + token
  g = reopen(g)
  assert.ok(g.project('corp').actions.some(a => a.card === p.uid && a.key === key))
  g.apply('corp', key)
  assert.equal(g.corp.clicks, 5)
  assert.ok(g.corp.discard.some(card => card.uid === p.uid))
})
