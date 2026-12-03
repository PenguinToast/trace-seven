import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { emptyCardStyles, equipStyles, grantStyles, styleCatalog, validCardStyles } from '../../cardStyles.ts'
import { artworkFor } from '../../ui/cards/artwork.ts'

test('Two players can use different editions of a double-sided identity without changing their decks', t => {
  const identity = cards.earth_station_sea_headquarters
  const [front, back] = [identity.art, identity.faces[0].art]
  const ids = ['earth_dawn', 'earth_dusk']
  for (const id of ids) {
    styleCatalog.set(id, { id, slot: identity.id, name: id, prints: [
      { card: identity.id, art: '/' + id + '.svg' },
      { card: identity.id, face: 1, art: '/' + id + '_back.svg' },
    ] })
    t.after(() => { styleCatalog.delete(id) })
  }
  const owned = grantStyles(emptyCardStyles, ids)
  assert.equal(validCardStyles({ ...owned, equipped: ids }), false)
  const day = equipStyles(owned, [ids[0]], true)
  const night = equipStyles(day, [ids[1]], true)
  assert.deepEqual(night.equipped, [ids[1]])
  assert.deepEqual([front, back].map(artworkFor(day.equipped)), ['/earth_dawn.svg', '/earth_dawn_back.svg'])
  assert.deepEqual([front, back].map(artworkFor(night.equipped)), ['/earth_dusk.svg', '/earth_dusk_back.svg'])
  assert.deepEqual([identity.art, identity.faces[0].art], [front, back])
})
