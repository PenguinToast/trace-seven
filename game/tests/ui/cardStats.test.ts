import test from 'node:test'
import assert from 'node:assert/strict'
import { cardStats } from '../../ui/cards/cardStats.ts'
import { choiceLabels } from '../../ui/table/choiceLabels.ts'
import { fixture, install, live } from '../rulings/corpRulingsHelpers.ts'

test('Both seats can see placed advancement without revealing the agenda or its requirement', () => {
  const g = fixture()
  const agenda = install(g, 'offworld_office', 'new')
  agenda.counters.advancement = 2
  const root = (side: 'corp' | 'runner') =>
    g.project(side).servers.find((s) => s.id === agenda.server)!.root[0]
  assert.equal(root('corp').advancement, 4)
  assert.equal(root('runner').id, undefined)
  assert.deepEqual(cardStats(root('corp')), cardStats(root('runner')))
  assert.deepEqual(cardStats(root('runner')), [
    { kind: 'advancement', count: 2, description: '2 advancement counters' },
  ])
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
  assert.deepEqual(stats(), ['Strength 0', ...visible])
  ice.rezzed = false
  assert.deepEqual(stats(), ['Unrezzed', ...visible])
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
  assert.deepEqual([...labels.values()], ['Rig · 1 virus counter', 'Rig · 2 virus counters'])
})
