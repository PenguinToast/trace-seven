import test from 'node:test'
import assert from 'node:assert/strict'
import { parseList, exportList } from '../../ui/deckText.ts'
import { library, skirmishOpponents } from '../../lists.ts'
import { cards, validate } from '../../catalog.ts'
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

test('Import keeps repairable quantities but rejects counts that cannot be saved', () => {
  const runner = cards[library['spar-anarch'].identity].title
  const load = (lines: string) => parseList(runner + '\n' + lines, 'standard')
  const draft = load('3 Sure Gamble\n1 Sure Gamble')
  assert.equal(draft.cards.sure_gamble, 4)
  assert(validate(draft).some(error => error.includes('Sure Gamble')))
  assert.throws(() => load('99 Sure Gamble\n1 Sure Gamble'), /quantity/)
  assert.throws(() => load('0 Sure Gamble'), /quantity/)
})
