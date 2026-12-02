import assert from 'node:assert/strict'
import test from 'node:test'
import { deckStats, validate } from '../../catalog.ts'
import { library } from '../../lists.ts'
import { parseNetrunnerDBDeck } from '../../ui/deckPrintings.ts'

test('NetrunnerDB 99237 reproduces the Worlds deck including earlier Mystic Maemi and Revolver printings', () => {
  // Public API fields from the 2026 winning Runner list. The identity is
  // included in the printing counts, but it is not part of the 45 cards.
  const deck = parseNetrunnerDBDeck({ success: true, data: [{
    name: 'goodstuff MuslihaT (Worlds 2026 winner)',
    cards: {
      26007: 1, 26018: 3, 26072: 2, 26074: 3, 26075: 1, 30008: 1, 30028: 2, 30029: 1,
      30030: 3, 32002: 3, 33010: 1, 33012: 3, 33013: 3, 33017: 1, 33066: 1, 34014: 2,
      34015: 2, 34018: 2, 34019: 1, 34030: 3, 35013: 1, 35014: 3, 35017: 3,
    },
  }] }, 'standard')
  assert.equal(deck.name, 'goodstuff MuslihaT (Worlds 2026 winner)')
  assert.equal(deck.identity, library.nrdb99237.identity)
  assert.deepEqual(deck.cards, library.nrdb99237.cards)
  assert.equal(deckStats(deck).size, 45)
  assert.deepEqual(validate(deck), [])
})

test('A single deck merges reprints, keeps repairable cards, and drops unrelated publication fields', () => {
  const deck = parseNetrunnerDBDeck({
    name: '  Weyland\n\u202e \u0000HQ  ',
    description: '<p>Public notes</p>',
    cards: { 30059: 1, 1110: 1, 20132: 1, 30075: 2 },
  }, 'startup')
  assert.deepEqual(deck, {
    name: 'Weyland HQ', side: 'corp', identity: 'weyland_consortium_built_to_last',
    format: 'startup', cards: { hedge_fund: 4 },
  })
  assert.ok(validate(deck).some(message => message.includes('Hedge Fund')))
  const longName = 'a'.repeat(119) + '🔥'
  assert.equal(parseNetrunnerDBDeck({ name: longName, cards: { 30059: 1 } }, 'standard').name, 'a'.repeat(119))
})

test('Import rejects unavailable cards, invalid counts and ambiguous decks without silently dropping entries', () => {
  const read = (cards: unknown) => parseNetrunnerDBDeck({ cards }, 'standard')
  assert.throws(() => read({ 30001: 1, '01001': 1, '01002': 3 }), /01001.*01002/)
  assert.throws(() => read({ 30001: 1, 30030: 99, '01050': 1 }), /Sure Gamble/)
  for (const count of [0, -1, 2.5, '3', null]) {
    assert.throws(() => read({ 30001: 1, 30030: count }), /Sure Gamble/)
  }
  for (const cards of [{ 30030: 1 }, { 30001: 2 }, { 30001: 1, 30059: 1 }]) {
    assert.throws(() => read(cards), /identity/)
  }
  assert.throws(() => parseNetrunnerDBDeck({ data: [] }, 'standard'), /No deck/)
  assert.throws(() => parseNetrunnerDBDeck({ data: [{}, {}] }, 'standard'), /one NetrunnerDB deck/)
  assert.throws(() => read([]), /quantities/)
})
