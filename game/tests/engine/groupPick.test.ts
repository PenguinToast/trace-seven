import { eventNumber } from '../../engine/eventWindow.ts'
import { reopen } from './restore.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { InvalidPick } from '../../engine/groupPick.ts'
import { fixture, start, add, install, step } from '../rulings/corpRulingsHelpers.ts'

function runnerTurn(g: ReturnType<typeof fixture>) {
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  while (g.actingSeat === 'corp') step(g, 'select')
}

test('A private Cataloguer order preserves exact copies across a restart', () => {
  function setup() {
    const g = fixture(true)
    install(g, 'cataloguer')
    runnerTurn(g)
    for (const id of ['tithe', 'palisade', 'tithe', 'offworld_office']) add(g, id, 'deck')
    const run = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!
    g.apply('runner', run.key)
    while (!g.project('runner').pickGroup) {
      const v = g.project(g.actingSeat)
      g.apply(v.side, v.actions.find(a => a.kind === 'continue' || a.answer)!.key)
    }
    return g
  }
  const g = setup(), copy = reopen(g)
  const top = g.corp.deck.slice(0, 4)
  assert.equal(g.project('spectator').pickGroup, undefined)
  assert.equal(g.project('corp').pickHint, undefined)
  const actions = g.project('runner').actions
  assert.ok(actions.every(a => !a.card))
  const keys = [4, 2, 3, 1].map(n => actions.find(a => a.deckPosition === n)!.key)
  const otherBranch = reopen(g)
  otherBranch.upgradeMenu('offline', 1)
  const stale = otherBranch.project('runner').actions.find(a => a.deckPosition === 1)!.key
  const before = g.frame()
  for (const pickKeys of [keys.slice(0, 3), [...keys.slice(0, 3), keys[1]],
    [...keys.slice(0, 3), stale], [...keys, ...keys], keys.slice().reverse()])
    assert.throws(() => g.apply('runner', keys[0], { pickKeys }), InvalidPick)
  assert.deepEqual(g.frame(), before)
  g.apply('runner', keys[0], { pickKeys: keys })
  assert.deepEqual(g.corp.deck.slice(0, 4), [top[3], top[1], top[2], top[0]])
  assert.equal(g.run, undefined)
  copy['current'].options.reverse()
  copy.apply('runner', keys[0], { pickKeys: keys })
  assert.deepEqual(copy.frame(), g.frame())
})

test('Harmony validates distinct titles before any move and commits an optional subset', () => {
  const g = fixture()
  const event = add(g, 'harmony_ar_therapy')
  const cards = ['unity', 'cleaver', 'cleaver', 'jailbreak'].map(id => add(g, id, 'discard'))
  runnerTurn(g)
  step(g, 'play', event)
  const actions = g.project('runner').actions
  const [unity, a, b] = cards.map(card => actions.find(o => o.card === card.uid)!.key)
  const before = g.frame()
  assert.throws(() => g.apply('runner', a, { pickKeys: [a, b] }), InvalidPick)
  assert.deepEqual(g.frame(), before)
  g.apply('runner', b, { pickKeys: [b, unity] })
  assert.deepEqual(cards.map(c => c.zone), ['deck', 'discard', 'deck', 'discard'])
  assert.equal(g.project('runner').phase, 'action')
  const [shuffle] = g.project('corp').events!.filter(e => e.kind === 'shuffle')
  const action = before.runner.events!.find(e => e.kind === 'play' && e.uid === event.uid)!.action
  assert.ok(action)
  assert.deepEqual(shuffle, {
    kind: 'shuffle', side: 'runner', source: event.id, from: 'discard', count: 2, at: shuffle.at, action,
    cause: { kind: 'card', id: event.id, uid: event.uid, playEvent: eventNumber(before.corp, before.corp.events!.find(e => e.kind === 'play' && e.uid === event.uid)!) },
  })
})

test('Simulation Reset ends a partial trash group before asking which cards to shuffle', () => {
  const g = fixture()
  const op = add(g, 'simulation_reset')
  start(g)
  const a = add(g, 'nico_campaign'), b = add(g, 'nico_campaign')
  add(g, 'palisade', 'discard')
  step(g, 'play', op)
  assert.deepEqual(g.project('corp').promptMessage, { key: 'Trash up to {0} cards from HQ', args: { 0: 5 } })
  const pickKeys = [a,b].map(p => g.project('corp').actions.find(o => o.card === p.uid)!.key)
  g.apply('corp', pickKeys[0], { pickKeys })
  const next = g.project('corp')
  assert.equal(next.pickProgress?.limit, 2)
  assert.deepEqual(next.pickProgress?.picked, [])
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'discard')
  assert.ok(next.actions.some(o => o.card === b.uid))
  assert.throws(() => g.apply('corp', pickKeys[0], { pickKeys }))
})

test('Longevity Serum trashes its HQ choices together before a separate Archives choice', () => {
  const g = fixture()
  const serum = install(g, 'longevity_serum', 'new')
  serum.counters.advancement = 3
  start(g)
  const a = add(g, 'palisade'), b = add(g, 'offworld_office')
  step(g, 'score', serum)
  assert.deepEqual(g.project('corp').promptMessage, { key: 'Trash any number of cards from HQ' })
  // A seat can still submit individual picks. Neither target moves early.
  step(g, 'select', a)
  assert.equal(a.zone, 'hand')
  const key = g.project('corp').actions.find(o => o.card === b.uid)!.key
  g.apply('corp', key, { pickKeys: [key] })
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'discard')
  assert.equal(a.marks.trashBatch, b.marks.trashBatch)
  assert.equal(g.project('runner').pickProgress, undefined)
  const recycle = g.project('corp').actions.find(o => o.card === b.uid)!.key
  g.apply('corp', recycle, { pickKeys: [recycle] })
  assert.equal(b.zone, 'deck')
  assert.equal(a.zone, 'discard')
})
