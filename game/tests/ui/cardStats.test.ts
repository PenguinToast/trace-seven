import test from 'node:test'
import assert from 'node:assert/strict'
import { cardStats, readingFace } from '../../ui/cards/cardStats.ts'
import { choiceLabels } from '../../ui/table/choiceLabels.ts'
import { add, exercise, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'

test('Both seats can see placed advancement without revealing the agenda or its requirement', () => {
  const g = fixture()
  const agenda = install(g, 'offworld_office', 'new')
  agenda.counters.advancement = 2
  const root = (side: 'corp' | 'runner') =>
    g.project(side).servers.find((s) => s.id === agenda.server)!.root[0]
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
  const g = fixture()
  const agenda = install(g, 'sacrifice_zone_expansion', 'new')
  for (const side of ['runner', 'corp'] as const) {
    const root = g.project(side).servers.find((s) => s.id === agenda.server)!.root[0]
    assert.equal(root.id, 'sacrifice_zone_expansion')
    assert.ok(!root.rezzed && !root.facedown)
  }
})

test('The Corp can distinguish two copies in Archives without identifying the facedown one to the Runner', () => {
  const g = fixture()
  const hidden = add(g, 'hedge_fund', 'discard')
  add(g, 'hedge_fund', 'discard').faceup = true
  const pile = (side: 'corp' | 'runner') => g.project(side).corp.discard
  assert.deepEqual(pile('corp').map(f => [f.id, !!f.facedown]), [['hedge_fund', false], ['hedge_fund', true]])
  assert.deepEqual(pile('runner')[1], { uid: hidden.uid })
  exercise(g.breach('archives'))
  assert.deepEqual(pile('runner'), pile('corp'))
  assert.ok(pile('corp').every(f => f.id === 'hedge_fund' && !f.facedown))
})

test('Derezzing Echo hides its strength and leaves its counters and hosted card visible', () => {
  const g = fixture()
  const ice = live(g, 'echo', 'rd')
  ice.counters.advancement = 4
  install(g, 'physarum_entangler')
  const stats = () => {
    const face = g.project('runner').servers.find((s) => s.id === 'rd')!.ice[0]
    return cardStats(face, { strength: true, unrezzed: true, hosted: true }).map((s) => s.description)
  }
  const visible = ['4 advancement counters', '1 power counter', '1 hosted card']
  const owner = () => g.project('corp').servers.find((s) => s.id === 'rd')!.ice[0]
  assert.deepEqual(stats(), ['Strength 0', ...visible])
  assert.ok(!owner().facedown)
  ice.rezzed = false
  assert.equal(cardStats(owner(), { unrezzed: true })[0].description, 'Facedown · Unrezzed')
  const hidden = g.project('runner').servers.find(s => s.id === 'rd')!.ice[0]
  assert.deepEqual(readingFace(hidden), { uid: ice.uid, id: 'echo' })
  assert.equal(hidden.id, undefined)
  assert.deepEqual(stats(), ['Previously seen · Unrezzed', ...visible])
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
  const g = fixture()
  const actions = [1, 2].map((n) => {
    const p = install(g, 'audrey_v2')
    p.counters.virus = n
    return { key: String(n), card: p.uid, kind: 'select', label: p.card.title }
  })
  const labels = choiceLabels(g.project('runner'), actions)
  assert.deepEqual([...labels.values()], ['Rig · #1 · 1 virus counter', 'Rig · #2 · 2 virus counters'])
})
