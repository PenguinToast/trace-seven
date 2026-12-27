import { examples } from './examples.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { cardChoices } from '../../ui/table/board.ts'
import { pickDraft } from '../../ui/cards/pickDraft.ts'

const samples = examples('pickCopies')

// The samples follow the choice sequence. Never merge distinct legal keys
// when a title represents more than one individually selectable copy.
const pickers = {
  search: 0, declined: 1, touchUps: 2, secondPick: 3,
  install: 4, shuffle: 5, retirementPlan: 6, access: 7,
}
function picker(stage: keyof typeof pickers) {
  const view = samples.view('picker/view', pickers[stage])
  return cardChoices(view, view.actions)!
}

test('A search offers each title once, can still fail to find, and resumes with the exact selected copy', () => {
  const { items } = picker('search')
  assert.deepEqual(items.map(({ a, copies }) => [a.id, copies.length]), [['buzzsaw', 1], ['cleaver', 3]])
  assert.ok(items.every(item => !item.a.deckPosition))
  assert.deepEqual(samples.view('search-offers-each-title-once/corp').actions, [])
  assert.deepEqual(samples.view('search-offers-each-title-once/spectator').actions, [])
  const selected = items.find(item => item.a.id === 'cleaver')!
  assert.equal(new Set(selected.copies.map(a => a.card)).size, 3)
  assert.equal(new Set(selected.copies.map(a => a.key)).size, 3)
  const resumed = samples.frame('search-offers-each-title-once/frame')
  assert.deepEqual(resumed, samples.frame('search-offers-each-title-once/frame2'))
  assert.equal(resumed.runner.runner.hand.at(-1)?.id, 'cleaver')
  assert.equal(resumed.runner.runner.deck, 3)
  assert.equal(picker('declined').alternatives.length, 1)
})

test('Touch-ups can choose the same revealed title twice without publishing grip handles', () => {
  const type = samples.view('touch-ups-can-choose-the/type').actions.find(a => a.label.toLowerCase() === 'program')
  assert.ok(type, 'The Corp can name Program before looking at the grip')
  for (const [stage, count] of [['touchUps', 3], ['secondPick', 2]] as const) {
    const { items, alternatives } = picker(stage)
    assert.equal(items.length, 1)
    assert.equal(items[0].copies.length, count)
    assert.ok(items[0].copies.every(a => !a.card))
    assert.equal(alternatives[0].mode, 'decline')
  }
})

test('Harmony offers one copy per title and honors a physical selection made from the heap', () => {
  const v = samples.view('harmony-offers-one-copy-per/runner'), choices = cardChoices(v, v.actions)!
  assert.equal(choices.items.length, 2)
  const tile = choices.items.find(item => item.a.id === 'cleaver')!
  assert.equal(tile.copies.length, 2)
  let keys: string[] = []
  const draft = () => pickDraft(v, choices, keys, next => { keys = next })!
  draft().toggle(tile.copies[1])
  assert.ok(draft().picked(tile.a))
  draft().toggle(tile.a)
  assert.deepEqual(keys, [])
  draft().toggle(tile.copies[1])
  assert.deepEqual(keys, [tile.copies[1].key])
})

test('Gachapon groups identical installs, then allows two copies in the same shuffle', () => {
  const tile = picker('install').items.find(item => item.a.id === 'cleaver')!
  assert.equal(tile.copies.length, 3)
  assert.equal(tile.a.installCost, 1)
  const { items } = picker('shuffle')
  assert.equal(items.length, 5)
  const keys = items.filter(({ a }) => a.id === 'cleaver' || a.id === 'unity').map(item => item.a.key)
  assert.equal(keys.length, 3)
})

test('Archives keeps faceup and facedown copies separate when choosing an install', () => {
  const { items } = picker('retirementPlan')
  assert.deepEqual(items.map(item => [!!item.face.facedown, item.copies.length]), [[true, 2], [false, 1]])
})

test('An Archives tile represents one access at a time, even when every agenda is identical', () => {
  assert.ok(samples.view('archives-tile-represents-one-access/run').actions.some(a => a.kind === 'run' && a.server === 'archives'))
  const { items } = picker('access')
  assert.equal(items.length, 1)
  assert.equal(items[0].copies.length, 2)
  for (const index of [1, 2]) {
    const v = samples.view('archives-tile-represents-one-access/runner', index - 1)
    assert.equal(v.accessing?.index, index)
    assert.equal(v.accessing?.total, 2)
  }
})

test('NRDB 182 · Information Sifting accepts an intermediate pile size in one selection', () => {
  const v = samples.view('nrdb-182-information-sifting-accepts/corp'), choices = cardChoices(v, v.actions)!
  assert.equal(choices.items.length, 5)
  const keys = choices.items.slice(0, 2).map(item => item.a.key)
  assert.equal(pickDraft(v, choices, [], () => {})?.canCommit, false)
  assert.equal(pickDraft(v, choices, keys, () => {})?.canCommit, true)
  const actions = samples.view('nrdb-182-information-sifting-accepts/actions').actions
  assert.ok(actions.some(a => a.label === 'Pile 1 · 2 cards'))
  assert.ok(actions.some(a => a.label === 'Pile 2 · 3 cards'))
})
