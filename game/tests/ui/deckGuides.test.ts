import test from 'node:test'
import assert from 'node:assert/strict'
import { cards, cardLegality } from '../../catalog.ts'
import { library, rebootRatings } from '../../lists.ts'
import { deckGuides } from '../../ui/deckGuides.ts'
import { language } from '../../ui/i18n/translator.ts'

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
