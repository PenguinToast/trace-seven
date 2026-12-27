import { examples } from './examples.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { cardStats, readingFace } from '../../ui/cards/cardStats.ts'
import { choiceLabels } from '../../ui/table/choiceLabels.ts'

const samples = examples('cardStats')

test('Both seats can see placed advancement without revealing the agenda or its requirement', () => {
  const agenda = { uid: '86UT8AlWwvFZes', id: 'offworld_office', server: 'remote1' }
  const root = (side: 'corp' | 'runner') =>
    samples.view('both-seats-can-see-placed/root', Number(side === 'runner')).servers.find((s) => s.id === agenda.server)!.root[0]
  assert.equal(root('corp').advancement, 4)
  assert.equal(root('runner').id, undefined)
  assert.deepEqual(cardStats(root('corp')), [
    { kind: 'facedown', count: undefined, description: 'Facedown' },
    ...cardStats(root('runner')),
  ])
  assert.deepEqual(cardStats(root('runner')), [
    { kind: 'advancement', count: 2, description: '2 advancement counters' },
  ])
})

test('An installed faceup agenda is public without being rezzed', () => {
  const agenda = { uid: '86UT8AlWwvFZes', id: 'sacrifice_zone_expansion', server: 'remote1' }
  for (const side of ['runner', 'corp'] as const) {
    const root = samples.view('installed-faceup-agenda-public-without/root', Number(side === 'corp')).servers.find((s) => s.id === agenda.server)!.root[0]
    assert.ok(!root.rezzed && !root.facedown)
    assert.equal(root.id, 'sacrifice_zone_expansion')
  }
})

test('The Corp can distinguish two copies in Archives without identifying the facedown one to the Runner', () => {
  const hidden = { uid: 'sUaCutnJ_P4ii2', id: 'hedge_fund' }
  const pile = (index: number) => samples.view('the-corp-can-distinguish-two/pile', index).corp.discard
  assert.deepEqual(pile(0).map(f => [f.id, !!f.facedown]), [['hedge_fund', false], ['hedge_fund', true]])
  assert.deepEqual(pile(1)[1], { uid: hidden.uid })
  assert.deepEqual(pile(2), pile(3))
  assert.ok(pile(4).every(f => f.id === 'hedge_fund' && !f.facedown))
})

test('Derezzing Echo hides its strength and leaves its counters and hosted card visible', () => {
  const ice = { uid: '86UT8AlWwvFZes', id: 'echo', server: 'rd' }
  const stats = (index: number) => {
    const face = samples.view('derezzing-echo-hides-its-strength/face', index).servers.find((s) => s.id === 'rd')!.ice[0]
    return cardStats(face, { strength: true, unrezzed: true, hosted: true }).map((s) => s.description)
  }
  const visible = ['4 advancement counters', '1 power counter', '1 hosted card']
  const owner = (index: number) => samples.view('derezzing-echo-hides-its-strength/owner', index).servers.find((s) => s.id === 'rd')!.ice[0]
  assert.deepEqual(stats(0), ['Strength 0', ...visible])
  assert.ok(!owner(0).facedown)
  assert.equal(cardStats(owner(1), { unrezzed: true })[0].description, 'Facedown · Unrezzed')
  const hidden = samples.view('derezzing-echo-hides-its-strength/hidden').servers.find(s => s.id === 'rd')!.ice[0]
  assert.deepEqual(readingFace(hidden), { uid: ice.uid, id: 'echo' })
  assert.equal(hidden.id, undefined)
  assert.deepEqual(stats(1), ['Previously seen · Unrezzed', ...visible])
})

test('Scored and hosted counters retain their meanings and empty counters disappear', () => {
  const counters = { hostedBadPub: 2, badPub: 1, credit: 1, agenda: 4, virus: 0 }
  const stats = cardStats({ uid: 'card', counters, strength: -1 }, { strength: true })
  assert.deepEqual(
    stats.map((s) => s.description),
    ['Strength -1', '4 agenda counters', '1 hosted credit', '3 bad publicity counters'],
  )
})

test('Duplicate rig choices use remaining counters to identify the right copy', () => {
  const view = samples.view('duplicate-rig-choices-use-remaining/labels')
  const actions = view.rig.map((p, i) => ({ key: String(i), card: p.uid, kind: 'select', label: 'Audrey v2' }))
  const labels = choiceLabels(view, actions)
  assert.deepEqual([...labels.values()], ['Rig · #1 · 1 virus counter', 'Rig · #2 · 2 virus counters'])
})
