import test from 'node:test'
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { language } from '../../ui/i18n/translator.ts'
import { deckSummary } from '../../ui/deckSummary.ts'

const en = language('en')

test('A written plan takes precedence over a generated summary', () => {
  assert.equal(deckSummary({ ...decks.docklands, plan: '  Pressure HQ.\n' }, en), 'Pressure HQ.')
})

test('Generated examples distinguish designs sharing a translation while a player’s plan stays literal', () => {
  const fr = language('fr', { 'local/06078/title': 'Reprise' })
  const deck = { ...decks.docklands, plan: '', cards: { reprise: 1, trade_in: 2 } }
  const summary = deckSummary(deck, fr)
  assert.ok(summary.includes('Reprise (Trade-In) (×2)'))
  assert.ok(summary.includes('Reprise (×1)'))
  assert.equal(deckSummary({ ...deck, plan: 'Try Trade-In.' }, fr), 'Try Trade-In.')
})

test('Runner summaries count copies and highlight imports regardless of list order', () => {
  const deck = {
    ...decks.docklands,
    plan: ' ',
    cards: { bravado: 3, unity: 2, cleaver: 2, mayfly: 1, sure_gamble: 3 },
  }
  const summary = deckSummary(deck, en)
  assert.match(summary, /Icebreakers ×5.*Run events ×3/)
  assert.match(summary, /Cleaver \(×2\).*Unity \(×2\)/)
  assert.equal(summary, deckSummary({ ...deck, cards: Object.fromEntries(Object.entries(deck.cards).reverse()) }, en))
})

test('Corp summaries count agendas separately from points and ignore removed cards', () => {
  const summary = deckSummary({
    ...decks.built,
    plan: undefined,
    cards: { offworld_office: 3, palisade: 1, seamless_launch: 0 },
  }, en)
  assert.match(summary, /Agendas ×3.*Ice ×1/)
  assert.match(summary, /Offworld Office \(×3\).*Palisade \(×1\)/)
  assert.doesNotMatch(summary, /Seamless Launch/)
})
