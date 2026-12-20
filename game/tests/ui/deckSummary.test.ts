import test from 'node:test'
import assert from 'node:assert/strict'
import { cards, cardLegality, decks } from '../../catalog.ts'
import { library, rebootRatings } from '../../lists.ts'
import { deckGuides } from '../../ui/deckGuides.ts'
import { language } from '../../ui/i18n/translator.ts'
import { deckSummary } from '../../ui/deckSummary.ts'

const en = language('en')

test('Community tips link to the Reboot edition even for cards outside the deck', () => {
  for (const id of Object.keys(rebootRatings)) {
    const guide = deckGuides[id]
    assert.ok(guide?.strategy && typeof guide.watch === 'object')
    for (const tip of [guide.strategy, guide.watch]) {
      const refs = en.parts(tip).flatMap(p => p.kind === 'card' ? [p.id] : [])
      assert.deepEqual(refs, Array.from(tip.key.matchAll(/\{(\w+)\}/g), m => m[1]))
      for (const ref of refs) assert.equal(cardLegality(cards[ref], library[id].format), 'legal')
    }
  }
  const hayley = deckGuides['reboot-precon-6']!.watch
  assert.ok(typeof hayley === 'object')
  const fr = language('fr', { [hayley.key]: 'Avant {reboot_indexing}, détruisez {reboot_jackson_howard}.' })
  assert.deepEqual(fr.parts(hayley).flatMap(p => p.kind === 'card' ? [p.id] : []),
    ['reboot_indexing', 'reboot_jackson_howard'])
})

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
