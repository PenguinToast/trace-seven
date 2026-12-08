import test from 'node:test'
import { english } from '../engine/messages.ts'
import assert from 'node:assert/strict'
import { banLists, cardLegality, cards, decks, deckStats, validate } from '../catalog.ts'
import { library, sparringSets } from '../lists.ts'

test('Each main faction has a Core Sets sparring list legal for both competitive formats', () => {
  const factions = Object.keys(sparringSets.faction).map((key) => {
    const deck = library[key]
    for (const format of ['core', 'startup', 'standard'])
      assert.deepEqual(validate({ ...deck, format }), [], key + ' in ' + format)
    return cards[deck.identity].faction
  })
  assert.deepEqual(factions.sort(), [
    'anarch',
    'criminal',
    'haas_bioroid',
    'jinteki',
    'nbn',
    'shaper',
    'weyland_consortium',
  ])
})

test('Advanced sparring adds a distinct Standard deck for each of the same factions', () => {
  const identities = Object.values(sparringSets.faction).map(d => d.identity)
  const factions = Object.keys(sparringSets.advanced).map(key => {
    const deck = library[key]
    assert.equal(deck.format, 'standard')
    assert.deepEqual(validate(deck), [], key)
    assert.ok(!identities.includes(deck.identity))
    return cards[deck.identity].faction
  })
  assert.deepEqual(factions.sort(), identities.map(id => cards[id].faction).sort())
})

test('Bans apply by card and identity in the selected format without affecting Open or Core', () => {
  for (const format of ['startup', 'standard']) {
    const list = banLists[format]!
    assert.equal(cardLegality(cards.nbn_reality_plus, format), 'legal')
    for (const id of list.banned) {
      const card = cards[id]
      assert.equal(cardLegality(card, 'open'), 'legal')
      assert.equal(cardLegality(card, format), 'banned')
      assert.ok(!card.formats.includes(format))
      const deck = structuredClone(card.side === 'runner' ? decks.conduit : decks.built)
      deck.format = format
      if (card.type === 'identity') deck.identity = id
      else deck.cards[id] = 1
      assert.ok(validate(deck).some((error) => error.includes(card.title) && error.includes(list.name)))
    }
  }
  assert.equal(cardLegality(cards.hoshiko_shiro_untold_protagonist, 'standard'), 'banned')
  assert.equal(cardLegality(cards.hoshiko_shiro_untold_protagonist, 'startup'), 'outside')
  assert.equal(cardLegality(cards.seamless_launch, 'startup'), 'banned')
  assert.equal(cardLegality(cards.seamless_launch, 'standard'), 'legal')
  for (const format of ['system_gateway', 'core']) {
    assert.equal(cardLegality(cards.offworld_office, format), 'legal')
    assert.equal(cardLegality(cards.cleaver, format), 'legal')
  }
})

test('Startup counts each copy of a large agenda and allows exactly four in Reality Plus', () => {
  const deck = structuredClone(decks.built)
  deck.format = 'startup'
  deck.identity = 'nbn_reality_plus'
  delete deck.cards.offworld_office
  delete deck.cards.seamless_launch
  Object.assign(deck.cards, { next_big_thing: 2, tithe: 3, amaze_amusements: 3 })
  assert.deepEqual(validate(deck), [])
  // Trade a two-pointer and a one-pointer for a fifth three-pointer.
  deck.cards.orbital_superiority--
  deck.cards.superconducting_hub--
  deck.cards.send_a_message++
  deck.cards.predictive_planogram++
  assert.deepEqual(validate(deck), [english(banLists.startup!.restrictions[0]) + ' You have 5.'])
  assert.deepEqual(validate({ ...deck, format: 'standard' }), [])
})

test('Deck edits respect influence, agenda points and faction restrictions', () => {
  const runner = structuredClone(decks.conduit)
  runner.cards.conduit++
  assert.match(validate(runner).join(), /influence/)
  const corp = structuredClone(decks.built)
  assert.equal(deckStats(corp).required, 18)
  corp.cards.tithe++
  corp.cards.longevity_serum = 1
  corp.cards.urtica_cipher = 3
  assert.equal(deckStats(corp).required, 20)
  assert.match(validate(corp).join(), /Longevity Serum is faction-only/)
  corp.identity = 'ampere_cybernetics_for_anyone'
  corp.format = 'open'
  const err = validate(corp).join()
  assert.match(err, /quantity of 1 to 1/)
  assert.doesNotMatch(err, /faction-only/)
})
