import test from 'node:test'
import assert from 'node:assert/strict'
import { reopen } from '../engine/restore.ts'
import { cardChoices } from '../../ui/table/board.ts'
import { pickDraft } from '../../ui/cards/pickDraft.ts'
import { add, fixture, install, start, step } from '../rulings/corpRulingsHelpers.ts'

type Game = ReturnType<typeof fixture>
function picker(g: Game) {
  const view = g.project(g.actingSeat)
  return cardChoices(view, view.actions)!
}

function runnerTurn(g: Game) {
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  while (g.actingSeat === 'corp') step(g, 'select')
}

test('A search offers each title once, can still fail to find, and resumes with the exact selected copy', () => {
  function search() {
    const g = fixture(true)
    const event = add(g, 'mutual_favor')
    runnerTurn(g)
    g.runner.deck.length = 0
    for (const id of ['cleaver', 'buzzsaw', 'cleaver', 'cleaver']) add(g, id, 'deck')
    step(g, 'play', event)
    return g
  }
  const g = search(), resumed = reopen(g), declined = search()
  const { items } = picker(g)
  assert.deepEqual(items.map(({ a, copies }) => [a.id, copies.length]), [['buzzsaw', 1], ['cleaver', 3]])
  assert.ok(items.every(item => !item.a.deckPosition))
  assert.deepEqual(g.project('corp').actions, [])
  assert.deepEqual(g.project('spectator').actions, [])
  const { card, key } = items.find(item => item.a.id === 'cleaver')!.a
  const chosen = g.runner.deck.find(p => p.uid === card)!
  g.apply('runner', key)
  assert.equal(chosen.zone, 'hand')
  assert.equal(g.runner.deck.filter(p => p.id === 'cleaver').length, 2)
  resumed.apply('runner', key)
  assert.deepEqual(resumed.frame(), g.frame())
  const before = declined.runner.deck.map(p => p.uid)
  declined.apply('runner', picker(declined).alternatives[0].key)
  assert.equal(declined.runner.deck.length, 4)
  assert.ok(declined.runner.deck.every(p => !before.includes(p.uid)))
})

test('Touch-ups can choose the same revealed title twice without publishing grip handles', () => {
  const g = fixture()
  install(g, 'offworld_office', 'new')
  const op = add(g, 'touch_ups')
  g.runner.hand.length = 0
  const copies = [add(g, 'cleaver'), add(g, 'cleaver'), add(g, 'cleaver')]
  start(g)
  step(g, 'play', op)
  const type = g.project('corp').actions.find(a => a.label.toLowerCase() === 'program')
  assert.ok(type, 'The Corp can name Program before looking at the grip')
  g.apply('corp', type.key)
  for (const count of [3, 2]) {
    const { items, alternatives } = picker(g)
    assert.equal(items.length, 1)
    assert.equal(items[0].copies.length, count)
    assert.ok(items[0].copies.every(a => !a.card))
    assert.equal(alternatives[0].mode, 'decline')
    g.apply('corp', items[0].a.key)
  }
  assert.equal(copies.filter(p => p.zone === 'deck').length, 2)
  assert.equal(g.runner.hand.length, 1)
})

test('Harmony offers one copy per title and honors a physical selection made from the heap', () => {
  const g = fixture()
  const op = add(g, 'harmony_ar_therapy')
  const a = add(g, 'cleaver', 'discard'), b = add(g, 'cleaver', 'discard')
  add(g, 'unity', 'discard')
  runnerTurn(g)
  step(g, 'play', op)
  const v = g.project('runner'), choices = cardChoices(v, v.actions)!
  assert.equal(choices.items.length, 2)
  const tile = choices.items.find(item => item.a.id === a.id)!
  assert.equal(tile.copies.length, 2)
  let keys: string[] = []
  const draft = () => pickDraft(v, choices, keys, next => { keys = next })!
  draft().toggle(tile.copies[1])
  assert.ok(draft().picked(tile.a))
  draft().toggle(tile.a)
  assert.deepEqual(keys, [])
  draft().toggle(tile.copies[1])
  g.apply('runner', keys[0], { pickKeys: keys })
  assert.equal(a.zone, 'deck')
  assert.equal(b.zone, 'discard')
})

test('Gachapon groups identical installs, then allows two copies in the same shuffle', () => {
  const g = fixture(), tool = install(g, 'gachapon')
  runnerTurn(g)
  const set = ['sure_gamble', 'jailbreak', 'unity', 'cleaver', 'cleaver', 'cleaver'].map(id => add(g, id, 'deck'))
  step(g, 'ability', tool)
  const tile = picker(g).items.find(item => item.a.id === 'cleaver')!
  assert.equal(tile.copies.length, 3)
  assert.equal(tile.a.installCost, 1)
  g.apply('runner', tile.a.key)
  const { items } = picker(g)
  assert.equal(items.length, 5)
  const keys = items.filter(({ a }) => a.id === 'cleaver' || a.id === 'unity').map(item => item.a.key)
  assert.equal(keys.length, 3)
  g.apply('runner', keys[0], { pickKeys: keys })
  assert.deepEqual(set.map(p => p.zone), ['other', 'other', 'deck', 'deck', 'deck', 'installed'])
})

test('Archives keeps faceup and facedown copies separate when choosing an install', () => {
  const g = fixture()
  const op = add(g, 'retirement_plan')
  const known = add(g, 'nico_campaign', 'discard')
  known.faceup = true
  const hidden = add(g, 'nico_campaign', 'discard')
  add(g, 'nico_campaign', 'discard')
  start(g)
  step(g, 'play', op)
  const { items } = picker(g)
  assert.deepEqual(items.map(item => [!!item.face.facedown, item.copies.length]), [[true, 2], [false, 1]])
  g.apply('corp', items[1].a.key)
  assert.equal(known.zone, 'installed')
  assert.equal(hidden.zone, 'discard')
})

test('An Archives tile represents one access at a time, even when every agenda is identical', () => {
  const g = fixture()
  runnerTurn(g)
  g.corp.discard.length = 0
  const agendas = [add(g, 'offworld_office', 'discard'), add(g, 'offworld_office', 'discard')]
  const run = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'archives')!
  g.apply('runner', run.key)
  step(g, 'continue')
  const { items } = picker(g)
  assert.equal(items.length, 1)
  assert.equal(items[0].copies.length, 2)
  g.apply('runner', items[0].a.key)
  for (const index of [1, 2]) {
    const v = g.project('runner')
    assert.equal(v.accessing?.index, index)
    assert.equal(v.accessing?.total, 2)
    g.apply('runner', v.actions.find(a => a.access === 'steal')!.key)
    assert.equal(g.runner.points, index * 2)
  }
  assert.ok(agendas.every(p => p.zone === 'scored'))
})

test('NRDB 182 · Information Sifting accepts an intermediate pile size in one selection', () => {
  const g = fixture()
  const event = add(g, 'information_sifting')
  runnerTurn(g)
  step(g, 'play', event)
  while (g.project(g.actingSeat).actions.some(a => a.kind === 'continue')) step(g, 'continue')
  const v = g.project('corp'), choices = cardChoices(v, v.actions)!
  assert.equal(choices.items.length, 5)
  const keys = choices.items.slice(0, 2).map(item => item.a.key)
  assert.equal(pickDraft(v, choices, [], () => {})?.canCommit, false)
  assert.equal(pickDraft(v, choices, keys, () => {})?.canCommit, true)
  g.apply('corp', keys[0], { pickKeys: keys })
  const actions = g.project('runner').actions
  assert.ok(actions.some(a => a.label === 'Pile 1 · 2 cards'))
  assert.ok(actions.some(a => a.label === 'Pile 2 · 3 cards'))
})
