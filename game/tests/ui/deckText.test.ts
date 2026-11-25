import test from 'node:test'
import assert from 'node:assert/strict'
import { parseList, exportList } from '../../ui/deckText.ts'
import { library, skirmishOpponents } from '../../lists.ts'
import { validate } from '../../catalog.ts'
test('Published, campaign and skirmish lists round-trip through deck export with legal quantities and formats', () => {
  for (const deck of Object.values(library)) {
    const copy = parseList(exportList(deck), deck.format)
    assert.deepEqual(copy.cards, deck.cards)
    assert.equal(copy.identity, deck.identity)
    assert.deepEqual(validate(copy), [])
  }
  assert.throws(() => parseList(exportList(library.built) + '\n1 Unknown card', 'standard'))
})

test('Skirmish offers legal tournament and saved opponents across constructed formats, keeping teaching pairs separate', () => {
  const custom = {
    ...library.blackout,
    name: 'Two trails',
    cards: { ...library.blackout.cards, public_trail: 2 },
  }
  const all = { ...library, custom, invalid: { ...custom, cards: {} } }
  const options = skirmishOpponents(all, library.docklands)
  assert.equal(options.custom, custom)
  assert.equal(options.nrdb92415, library.nrdb92415)
  assert.equal(options.invalid, undefined)
  assert.equal(options['starter-corp'], undefined)
  assert.equal(options.snowmelt, undefined)
  assert.deepEqual(Object.keys(skirmishOpponents(all, library['boosted-runner'])), ['boosted-corp'])
})
