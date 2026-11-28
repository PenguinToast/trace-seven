import assert from 'node:assert/strict'
import test from 'node:test'
import { library } from '../../lists.ts'
import { copyName } from '../../ui/deckDraft.ts'
import { serializeProfile } from '../../server/accounts/profile.ts'

test('Duplicating a copy suggests an unused name that fits the deck and account limits', () => {
  const original = { ...library['spar-hb'], name: 'a'.repeat(112) + '🌱 Garden' }
  const first = { ...original, name: copyName(original, { original }) }
  const second = { ...original, name: copyName(first, { original, first }) }
  assert(first.name.endsWith(' (copy)'))
  assert(second.name.endsWith(' (copy 2)'))
  for (const deck of [first, second]) {
    assert(deck.name.length <= 120)
    assert.doesNotThrow(() => serializeProfile({ custom: { ['a'.repeat(64)]: deck } }))
  }
})
