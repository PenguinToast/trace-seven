import assert from 'node:assert/strict'
import test from 'node:test'
import { fixedList, type Deck } from '../../catalog.ts'
import { matchups, variedPasses } from './decks.ts'
import { audit, nearest } from './registration_audit.ts'

test('Copy distance ignores identity, distinguishes whole substitutions and retains ties', () => {
  const deck = (cards: Deck['cards'], identity = 'a'): Deck =>
    ({ name: 'example', side: 'corp', format: 'open', identity, cards })
  const d = deck({ x: 3, y: 2 })
  const templates = [deck({ x: 3, z: 2 }), deck({ x: 3, w: 2 }, 'b')]
  assert.deepEqual(nearest(d, templates), { closest: [0, 1], edits: 2, overlap: .6, change: 'onePlayset' })
  assert.equal(nearest(d, [deck({ y: 2, x: 3 }, 'b')]).change, 'identityOnly')
  assert.equal(nearest(d, [deck({ x: 2, y: 3 })]).change, 'other')
  // A strict subset overlaps completely under the field test, but adding
  // the two missing copies still costs two edits.
  assert.deepEqual(nearest(d, [deck({ x: 3 })]), { closest: [0], edits: 2, overlap: 1, change: 'other' })
})

test('Repeating a registration pass changes opponents without inventing more card contexts', () => {
  const report = audit(variedPasses + 1)
  for (const seat of [report.corp, report.runner]) {
    const next = seat.rotation[variedPasses]
    assert.equal(next.newLists, 0)
    assert.equal(next.newPairs, next.slots - seat.teachingLists)
    assert.equal(seat.constructedLists, Object.values(seat.changes).reduce((n, v) => n + v, 0))
    assert.equal(seat.teachingSlots, report.rounds * 2)
    assert.ok(seat.details.every(d => d.templateLowerBound >= 1 &&
      d.templateLowerBound <= d.templateUpperBound && d.templateUpperBound <= d.lists))
  }
  const pairs = report.runner.rotation.flatMap(r => matchups('varied', r.round))
  const id = 'sure_gamble'
  const rows = pairs.filter(([, r]) => !fixedList(r.format) && r.cards[id])
  const distinct = (lists: Deck[]) =>
    new Set(lists.map(d => JSON.stringify([d.identity, Object.entries(d.cards).sort()]))).size
  const card = report.runner.details.find(d => d.id === id)!
  assert.ok(card.slots > card.lists)
  assert.equal(card.slots, rows.length)
  assert.equal(card.copies, rows.reduce((n, [, r]) => n + r.cards[id], 0))
  assert.equal(card.lists, distinct(rows.map(([, r]) => r)))
  assert.equal(card.opponents, distinct(rows.map(([c]) => c)))
  const others = new Set(rows.flatMap(([, r]) => Object.keys(r.cards)))
  others.delete(id)
  assert.equal(card.partners, others.size)
  assert.equal(card.alwaysTogether, [...others].filter(p => rows.every(([, r]) => r.cards[p])).length)
})

test('Co-occurrence counts each unordered non-identity pair once across all registrations', () => {
  const { corp } = audit(variedPasses)
  const rare = new Set(corp.details.filter(d => !d.identity && d.lists <= 3).map(d => d.id))
  const pairs = new Set<string>(), rarePairs = new Set<string>()
  const isolated = new Set(rare)
  for (const { round } of corp.rotation) for (const [d] of matchups('varied', round)) {
    if (fixedList(d.format)) continue
    const ids = Object.keys(d.cards).sort()
    ids.forEach((a, i) => {
      for (const b of ids.slice(i + 1)) {
        pairs.add(a + '/' + b)
        if (rare.has(a) && rare.has(b)) {
          rarePairs.add(a + '/' + b)
          isolated.delete(a)
          isolated.delete(b)
        }
      }
    })
  }
  assert.ok(rare.size && pairs.size)
  assert.equal(corp.coListedPairs, pairs.size)
  assert.equal(corp.pairsBothInAtMost3Lists, rarePairs.size)
  assert.equal(corp.rareCardsWithoutRarePartner, isolated.size)
})
