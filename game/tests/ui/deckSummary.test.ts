import test from 'node:test'
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { deckSummary } from '../../ui/deckSummary.ts'

test('A written plan takes precedence over a generated summary', () => {
  assert.equal(deckSummary({ ...decks.docklands, plan: '  Pressure HQ.\n' }), 'Pressure HQ.')
})

test('Runner summaries count copies and highlight imports regardless of list order', () => {
  const deck = {
    ...decks.docklands,
    plan: ' ',
    cards: { bravado: 3, unity: 2, cleaver: 2, mayfly: 1, sure_gamble: 3 },
  }
  const summary = deckSummary(deck)
  assert.match(summary, /5 icebreakers.*3 run events/)
  assert.match(summary, /Cleaver \(×2\).*Unity \(×2\)/)
  assert.equal(summary, deckSummary({ ...deck, cards: Object.fromEntries(Object.entries(deck.cards).reverse()) }))
})

test('Corp summaries count agendas separately from points and ignore removed cards', () => {
  const summary = deckSummary({
    ...decks.built,
    plan: undefined,
    cards: { offworld_office: 3, palisade: 1, seamless_launch: 0 },
  })
  assert.match(summary, /3 agendas.*1 piece of ice/)
  assert.match(summary, /Offworld Office \(×3\).*Palisade \(×1\)/)
  assert.doesNotMatch(summary, /Seamless Launch/)
})
