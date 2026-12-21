import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, type Deck } from '../../../catalog.ts'
import { matchups, variedPasses } from '../decks.ts'
import { eligibility } from './after_rotation.ts'
import { diverseRotation } from './diverse_rotation.ts'

const first = 1832
const pool = (d: Deck) => JSON.stringify([d.identity, Object.keys(d.cards).sort()])
const physical = (d: Deck) => JSON.stringify([d.identity, Object.entries(d.cards).sort()])

// Match by identity and titles, then check the role of every physical copy.
// Sorting within a seat allows opponent changes but preserves duplicate slots.
function profile(d: Deck) {
  const roles = Object.entries(d.cards).flatMap(([id, n]) => {
    const c = cards[id]
    return Array(n).fill(JSON.stringify([c.faction, c.type, c.points, c.subtypes.includes('icebreaker')]))
  })
  return JSON.stringify([d.format, d.side, pool(d), roles.length, roles.sort()])
}

function expand(start: number, count: number) {
  const { decks, registrations } = diverseRotation(start, count)
  assert.equal(registrations.length, count)
  return registrations.map(row => row.map(([c, r]) => [decks[c], decks[r]] as [Deck, Deck]))
}

test('Each ordinary pairing includes a list beyond every previous one-copy variant', () => {
  const stock = new Map<string, Deck[]>()
  const passes = Array.from({ length: variedPasses }, (_, i) => matchups('varied', i))
  for (const d of [...matchups('standard'), ...matchups('all'), ...passes.flat()].flat()) {
    const key = pool(d)
    const lists = stock.get(key) ?? []
    lists.push(d)
    stock.set(key, lists)
  }
  function fresh(d: Deck) {
    const lists = stock.get(pool(d))
    assert.ok(lists?.length)
    return lists.every(old => Object.entries(d.cards).reduce((sum, [id, n]) =>
      sum + Math.abs(n - old.cards[id]), 0) >= 4)
  }

  const legal = eligibility()
  const seen = new Set<string>()
  const rounds = expand(first, 3)
  for (const [i, pairs] of rounds.entries()) {
    const round = first + i
    const original = [...matchups('standard', round), ...matchups('varied', round)]
    assert.equal(pairs.length, 432)
    assert.deepEqual(pairs.slice(430), matchups('starter'))
    const prints = new Set(pairs.flat().flatMap(d => [d.identity, ...Object.keys(d.cards)]))
    assert.deepEqual(prints, new Set(Object.keys(cards)))
    for (const [start, end] of [[0, 161], [161, 430]]) {
      for (const side of [0, 1]) {
        const profiles = (rows: [Deck, Deck][]) => rows.slice(start, end).map(p => profile(p[side])).sort()
        assert.deepEqual(profiles(pairs), profiles(original))
      }
    }
    for (const pair of pairs.slice(0, 430)) {
      assert.ok(pair.every(legal))
      assert.ok(pair.some(fresh))
      seen.add(JSON.stringify(pair.map(physical)))
    }
  }
  assert.equal(seen.size, 430 * rounds.length)
  // Local table indices can change when restarting at an absolute round.
  assert.deepEqual(expand(first + 2, 1), rounds.slice(2))
})
