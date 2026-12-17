import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, fixedList, validate, type Deck } from '../../catalog.ts'
import { matchups, variedPasses } from './decks.ts'
import { exchange } from './exchange.ts'
import { familyLists } from './families.ts'

const key = (d: Deck) => JSON.stringify([d.identity, Object.entries(d.cards).sort()])
const size = (d: Deck) => Object.values(d.cards).reduce((n, c) => n + c, 0)
const family = (d: Deck) => Object.keys(d.cards).filter(id => d.side === 'corp'
  ? cards[id].type === 'agenda' : cards[id].subtypes.includes('icebreaker')).sort().join('/')

function marginals(decks: Deck[]) {
  const copies = new Map<string, number>()
  for (const d of decks) for (const [id, n] of Object.entries(d.cards)) {
    copies.set(id, (copies.get(id) ?? 0) + n)
  }
  return copies
}

function slots(d: Deck) {
  return Object.entries(d.cards).map(([id, n]) => {
    const c = cards[id]
    const roles = ['icebreaker', 'ai', 'decoder', 'fracter', 'killer'].filter(t => c.subtypes.includes(t))
    return [n, c.type, c.points, ...roles].join('/')
  })
}

test('A seed determines the exchanges without modifying any cached registration', () => {
  const p = matchups('varied', 0), before = JSON.stringify(p)
  const a = exchange(p, 'repeat')
  assert.notDeepEqual(a, exchange(p, 'different'))
  assert.deepEqual(a, exchange(p, 'repeat'))
  assert.equal(JSON.stringify(matchups('varied', 0)), before)
  assert.throws(() => exchange(p.slice(1), 'partial'), /full varied/)
  assert.throws(() => exchange(matchups('standard'), 'wrong'), /full varied/)
  assert.throws(() => exchange(p, ''), /seed/)
})

// Define the rare group once using the original full cycle. Compare the same
// group after the exchanges even when their number of distinct lists grows.
function diversity(decks: Deck[], rare: Set<string>) {
  const lists = new Set<string>(), pairs = new Set<string>(), partners = new Set<string>()
  let joined = 0
  for (const d of decks) {
    lists.add(key(d))
    const ids = Object.keys(d.cards).filter(id => rare.has(id)).sort()
    if (ids.length > 1) {
      joined++
      for (const id of ids) partners.add(id)
      ids.forEach((id, i) => {
        for (const other of ids.slice(i + 1)) pairs.add(id + '/' + other)
      })
    }
  }
  return { lists: lists.size, joined, pairs: pairs.size, partners: partners.size }
}

test('Whole playset swaps create new combinations and preserve legality and exclusions in every slot', t => {
  const swiss = new Set(matchups('swiss').flat().map(key))
  const original = Array.from({ length: 2 * variedPasses }, (_, i) => matchups('varied', i))
  const start = performance.now()
  const varied = original.map((pairs, i) => exchange(pairs, 'exchange-a/' + i))
  t.diagnostic(`${varied.length} varied rounds in ${(performance.now() - start).toFixed(1)} ms`)
  for (const side of [0, 1] as const) {
    const seat = side === 0 ? 'corp' : 'runner'
    const reserved = [...familyLists('dev', seat), ...familyLists('confirm', seat)]
    const packages = new Set(reserved.map(family))
    const limits = reserved.map(d => ({ size: size(d), entries: Object.entries(d.cards) }))
    const all: Deck[] = [], after: Deck[] = []
    for (const [round, pairs] of varied.entries()) {
      const input = original[round].map(p => p[side]), output = pairs.map(p => p[side])
      assert.equal(input.length, output.length)
      assert.deepEqual(marginals(input), marginals(output))
      for (const [i, d] of output.entries()) {
        const old = input[i]
        if (fixedList(old.format)) {
          assert.deepEqual(d, old)
          continue
        }
        all.push(old)
        after.push(d)
        assert.deepEqual([d.identity, d.format, d.side], [old.identity, old.format, old.side])
        assert.deepEqual(slots(d), slots(old))
        assert.ok(Object.keys(d.cards).filter(id => !old.cards[id]).length <= 2)
        const ids = Object.keys(d.cards)
        Object.keys(old.cards).forEach((id, j) => {
          if (d.cards[id]) assert.equal(ids[j], id)
        })
        assert.deepEqual(validate(d), [])
        assert.ok(!swiss.has(key(d)) && !packages.has(family(d)))
        const n = size(d)
        for (const other of limits) {
          const common = other.entries.reduce((s, [id, count]) => s + Math.min(d.cards[id] ?? 0, count), 0)
          assert.ok(common / Math.min(n, other.size) <= .75)
        }
      }
    }
    const templates = new Map(all.map(d => [key(d), d]))
    const counts = new Map<string, number>()
    for (const d of templates.values()) for (const id of Object.keys(d.cards))
      counts.set(id, (counts.get(id) ?? 0) + 1)
    const rare = new Set([...counts].filter(([, n]) => n <= 3).map(([id]) => id))
    const before = diversity(all, rare), result = diversity(after, rare)
    const novel = new Set(after.map(key).filter(k => !templates.has(k)))
    t.diagnostic(JSON.stringify({ seat, slots: all.length, rare: rare.size, before, result, novel: novel.size }))
    assert.ok(result.lists > before.lists && result.pairs > before.pairs)
    assert.ok(result.partners > rare.size / 2)
  }
})
