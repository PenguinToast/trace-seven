import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { deckContains, searchCards, searchTitles, suggestTitle } from '../../ui/workshop/search.ts'
import { language } from '../../ui/i18n/translator.ts'
import zhPack from '../../data/languages/zh-Hant.json' with { type: 'json' }
import frPack from '../../data/languages/fr.json' with { type: 'json' }
import { library } from '../../lists.ts'

const english = language('en')
const pool = Object.values(cards).filter(c => c.formats.includes('open'))
const names = (query: string) => searchCards(query, pool, english).map(card => card.title)

test('Workshop ranks names ahead of rules text, including alternate faces and unaccented spellings', () => {
  assert.equal(names('mic')[0], 'M.I.C.')
  assert.equal(names('paules cafe')[0], 'Pauleʼs Café')
  assert.equal(names('mahou shoujo')[0], 'Hoshiko Shiro: Untold Protagonist')
  assert.equal(names('penny')[0], 'Pennyshaver')
  assert.deepEqual(names('suer gamble'), [])
  assert.equal(suggestTitle('suer gamble', pool, english), 'Sure Gamble')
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

test('Localized factions, subtypes and multiword stat labels work alongside canonical queries', () => {
  const zh = language('zh-Hant', zhPack)
  const fr = language('fr', frPack)
  assert.deepEqual(searchCards('犯罪者 解碼模組 費用<=2', pool, zh), searchCards('criminal decoder cost<=2', pool, english))
  assert.deepEqual(searchCards('Coût d’effacement = 3', pool, fr), searchCards('trash=3', pool, english))
  assert.equal(searchTitles('孤立', pool, zh)[0], cards.isolation)
  assert.equal(searchTitles('Isolation', pool, zh)[0], cards.isolation)
})

test('Out-of-pool matches require card names, not matches on a symbol, faction or number', () => {
  const outside = [cards.offworld_office, cards.sure_gamble]
  assert.deepEqual(searchTitles('offworld', outside, english), [cards.offworld_office])
  for (const q of ['', 'cost=5', 'credit', 'neutral']) assert.deepEqual(searchTitles(q, outside, english), [])
})

test('Workshop combines localized and English terms without replacing the card or leaking a previous language', () => {
  const spanish = language('es')
  for (const name of ['Fondo de Cobertura', 'Fondos de Riesgo', 'Hedge Fund'])
    assert.equal(searchCards(name, pool, spanish)[0], cards.hedge_fund)
  const french = language('fr')
  assert.equal(searchCards('pari gagnez cost=5', pool, french)[0], cards.sure_gamble)
  const deck = library['spar-anarch']
  for (const word of ['truque', 'gamble', 'gagnez']) assert(deckContains(deck, word, french))
  assert(!deckContains(deck, 'truque', language('de')))

  const id = cards.hoshiko_shiro_untold_protagonist
  const localize = language('ja', undefined, {
    fields: { [id.code]: { text: 'このターンにカードを引く。' } },
    sheet: { [id.code]: '星子', [id.code + '/1']: '魔法少女' }, extra: {},
  })
  assert.deepEqual(searchTitles('少女', pool, localize), [id])
  assert.equal(searchCards('星子 Hoshiko', pool, localize)[0], id)
  assert.equal(searchCards('カードを引く', pool, localize)[0], id)
  assert.deepEqual(searchTitles('カードを引く', [id], localize), [])
  assert.deepEqual(searchCards('少女', [{ ...id, faces: [] }], localize), [])
  assert.deepEqual(searchCards('魔法少女', pool, english), [])
  assert.equal(searchTitles('mahou shoujo', pool, localize)[0], id)
})
