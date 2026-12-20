import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../../catalog.ts'
import { Match } from '../../../engine.ts'
import type { View } from '../../../types.ts'
import { seatEvidence } from '../worlds.ts'
import { Recall, totals } from './recall_coverage.ts'

function runner(): View {
  const game = new Match('recall', decks['starter-corp'], decks['starter-runner'])
  const view = seatEvidence(game, game.project('runner'))
  return { ...view, active: 'runner', decision: 'runner', phase: 'action', turn: 2,
    events: [], eventCount: 0,
    actions: ['credit', 'draw'].map(kind => ({ kind, label: '', key: kind })),
    get log(): string[] { throw Error('Unexpected log read') },
    get prompt(): string { throw Error('Unexpected prompt read') } }
}

test('typed R&D and HQ evidence ages through singletons and expires on shuffle and discard', () => {
  const v = runner(), record = new Recall(), counts = totals()
  v.events = [
    { kind: 'look', side: 'runner', at: 0, deck: 'corp', ids: ['palisade'] },
    { kind: 'reveal', side: 'corp', at: 0, from: 'hand', ids: ['hedge_fund', 'hedge_fund'] },
  ]
  v.eventCount = 2
  assert.deepEqual(record.observe(v, 'palisade', counts), { menu: true, rd: true, hq: true })
  assert.deepEqual([counts.both, counts.rdBeyondPrior, counts.hqBeyondPrior], [1, 0, 1])
  const menu = v.actions
  v.actions = menu.slice(0, 1)
  for (let i = 1; i < 15; i++)
    assert.deepEqual(record.observe(v, undefined, counts), { menu: false, rd: true, hq: true })
  v.actions = menu
  record.observe(v, 'hedge_fund', counts)
  assert.deepEqual([counts.rdAtLeast16, counts.hqAtLeast16, counts.menus], [0, 0, 2])
  record.observe(v, 'hedge_fund', counts)
  assert.deepEqual([counts.rdAtLeast16, counts.hqAtLeast16, counts.menus], [1, 1, 3])
  v.events = [{ kind: 'shuffle', at: 0, side: 'corp' }, { kind: 'discard', at: 0, side: 'corp', count: 1 }]
  v.eventCount = 4
  assert.deepEqual(record.observe(v, undefined, counts), { menu: true, rd: false, hq: false })
  assert.deepEqual([counts.rd, counts.hq, counts.either, counts.menus], [3, 3, 3, 4])
})

test('unknown ice ages follow visible location and exclude previously revealed prints', () => {
  const v = runner(), record = new Recall(), counts = totals()
  const [hq, rd] = v.servers
  hq.ice = [{ uid: 'older' }]
  record.observe(v, undefined, counts)
  v.turn++
  rd.ice = [{ uid: 'new' }]
  record.observe(v, undefined, counts)
  v.turn++
  hq.ice = []
  rd.ice = [{ uid: 'older' }, { uid: 'new', seenId: 'palisade' }]
  record.observe(v, undefined, counts)
  assert.deepEqual([counts.unknownIce, counts.olderIce, counts.mixedIceAges], [3, 1, 1])
})
