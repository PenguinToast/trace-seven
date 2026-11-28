import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { searchCards, searchTitles, suggestTitle } from '../../ui/workshop/search.ts'

const pool = Object.values(cards)
const names = (query: string) => searchCards(query, pool).map(card => card.title)

test('Workshop ranks names ahead of rules text, including alternate faces and unaccented spellings', () => {
  assert.equal(names('mic')[0], 'M.I.C.')
  assert.equal(names('paules cafe')[0], 'Pauleʼs Café')
  assert.equal(names('mahou shoujo')[0], 'Hoshiko Shiro: Untold Protagonist')
  assert.equal(names('penny')[0], 'Pennyshaver')
  assert.deepEqual(names('suer gamble'), [])
  assert.equal(suggestTitle('suer gamble', pool), 'Sure Gamble')
})

test('Subtype, faction, printed stats and phrases combine without treating missing stats as zero', () => {
  assert.deepEqual(names('decoder criminal cost <= 2 MU=1'), ["Cat's Cradle", 'Shibboleth'])
  assert(names('ice breaker').includes("Cat's Cradle"))
  assert(names('criminal decoders').includes("Cat's Cradle"))
  assert.deepEqual(names('gain 9 credits').slice(0, 2), ['Hedge Fund', 'Sure Gamble'])
  assert.deepEqual(names('event "gain 9 credits"'), ['Sure Gamble'])
  assert(names('hb points=2').includes('Project Ingatan'))
  assert.deepEqual(names('points=2 cost=0'), [])
  assert(names('"run R&D" virus').includes('Conduit'))
  assert(!names('"run R&D" virus').includes('Spin Doctor'))
})

test('Identity discovery uses abilities and deckbuilding limits, including singular tags in plural searches', () => {
  assert(names('tags size=40').includes('NBN: Reality Plus'))
  assert(!names('"tags" size=40').includes('NBN: Reality Plus'))
  assert(names('influence=17').includes('GameNET: Where Dreams are Real'))
  assert(!names('size=45 influence=0').includes('Ampère: Cybernetics For Anyone'))
})

test('Out-of-pool matches require card names, not matches on a symbol, faction or number', () => {
  const outside = [cards.offworld_office, cards.sure_gamble]
  assert.deepEqual(searchTitles('offworld', outside), [cards.offworld_office])
  for (const q of ['', 'cost=5', 'credit', 'neutral']) assert.deepEqual(searchTitles(q, outside), [])
})
