import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, validate, type Deck } from '../../../catalog.ts'
import { matchups } from '../decks.ts'
import { context, titles } from './runner_context.ts'

const sample = () => [...matchups('standard', 0), ...matchups('varied', 0)]
const breakers = (deck: Deck) => Object.entries(deck.cards).filter(([id]) => cards[id].subtypes.includes('icebreaker'))

function exposure(pairs: ReturnType<typeof sample>, sameIdentity = false) {
  const counts = new Map<string, number>()
  for (const [, d] of pairs) for (const [id, n] of Object.entries(d.cards)) {
    const k = [d.format, sameIdentity ? d.identity : cards[d.identity].faction, id].join('/')
    counts.set(k, (counts.get(k) ?? 0) + n)
  }
  return counts
}

test('Runner swaps conserve exposure, breakers, registration slots and both lesson games', () => {
  const base = sample(), before = JSON.stringify(base)
  const revised = context()(base, 2152)
  assert.equal(JSON.stringify(base), before)
  assert.deepEqual(context()(base, 2152), revised)
  assert.deepEqual(exposure(revised), exposure(base))
  const novel = new Set<string>(), stock = new Set(base.map(([, d]) => titles(d)))
  const formats = new Set<string>()
  for (const [i, [corp, deck]] of revised.entries()) {
    const [c, original] = base[i]
    assert.equal(corp, c)
    if (i >= 430) assert.equal(deck, original)
    if (deck === original) continue
    assert.equal(deck.identity, original.identity)
    assert.equal(deck.format, original.format)
    assert.deepEqual(validate(deck), [])
    assert.deepEqual(breakers(deck), breakers(original))
    assert.deepEqual(Object.values(deck.cards), Object.values(original.cards))
    const ids = Object.keys(original.cards), changed = Object.keys(deck.cards).filter((id, j) => id !== ids[j])
    assert.equal(changed.length, 1)
    const replaced = ids[Object.keys(deck.cards).indexOf(changed[0])]
    const a = cards[replaced], b = cards[changed[0]]
    for (const k of ['type', 'faction', 'cost', 'memory', 'influence', 'unique'] as const)
      assert.equal(a[k], b[k])
    assert.ok(!stock.has(titles(deck)) && !novel.has(titles(deck)))
    novel.add(titles(deck))
    formats.add(deck.format)
  }
  assert.deepEqual(formats, new Set(['open', 'standard']))
})

test('same-identity exchanges change combinations while holding all title exposures fixed per identity', () => {
  const base = sample()
  const revised = context(false, true)(base, 2232)
  assert.deepEqual(exposure(revised, true), exposure(base, true))
  const changed = revised.filter(([, deck], i) => titles(deck) !== titles(base[i][1]))
  assert.ok(changed.length > 0)
  for (const [, deck] of changed) assert.deepEqual(validate(deck), [])
  assert.deepEqual(revised.slice(430), base.slice(430))
})

test('a malformed round cannot move a lesson or swap a title across formats', () => {
  const base = sample(), change = context()
  assert.throws(() => change(base.slice(1), 2152), /complete training round/)
  for (const i of [161, 430]) {
    const invalid = base.slice()
    invalid[0] = base[i]
    assert.throws(() => change(invalid, 2152), /Unexpected training registration/)
  }
})
