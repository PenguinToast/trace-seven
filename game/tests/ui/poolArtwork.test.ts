import test from 'node:test'
import assert from 'node:assert/strict'
import { cards, formatId, cardSets } from '../../catalog.ts'
import { historyPools, inHistoryPool } from '../../formatHistory.ts'
import { cardPrintings, defaultCardPrint, printArt } from '../../ui/cards/printings.ts'
import { artworkFor } from '../../ui/cards/artwork.ts'
import { fullArt } from '../../ui/cards/cardArt.ts'
import { translated } from '../../ui/i18n/messages.ts'

const original = 'history:standard-core_set:'

test('every design admitted by an archived pool has a printing in that pool, independent of its list', () => {
  for (const c of Object.values(cards)) {
    const prints = cardPrintings[c.id]
    if (cardSets(c).filter(set => !set.startsWith('reboot_')).length > 1) assert.ok(prints, c.id)
    if (prints) assert.ok(prints.some(p => p.code === c.code && p.set === c.set), c.id)
    for (const pool of historyPools) {
      if (!inHistoryPool(pool.id, c.id)) continue
      const code = defaultCardPrint(c, formatId(pool, pool.list))
      const set = code === c.code ? c.set : prints?.find(p => p.code === code)?.set
      // Unchanged booster reprints share the original stock artwork.
      const reprint = pool.family === 'reboot' && code === c.code &&
        cardSets(c).some(id => id.startsWith('reboot_') && pool.sets.includes(id))
      assert.ok(reprint || set && pool.sets.includes(set), pool.id + ' ' + c.id)
      assert.equal(defaultCardPrint(c, formatId(pool, '')), code)
    }
  }
})

test('deck previews follow their pool until the player explicitly pins a printing, including stock', () => {
  const gamble = cards.sure_gamble
  const hedge = cards.hedge_fund
  assert.equal(defaultCardPrint(gamble, original), '01050')
  assert.equal(defaultCardPrint(gamble, 'history:standard-revised_core_set:'), '20056')
  assert.equal(defaultCardPrint(gamble, 'standard'), '30030')
  for (const locale of ['en', ...translated] as const) {
    for (const prints of Object.values(cardPrintings)) {
      for (const p of prints!) assert.ok(printArt(p.code, locale))
    }
    const auto = artworkFor([], false, locale)
    const game = auto.forFormats(original, 'standard')
    assert.equal(game(hedge.art), printArt('01110', locale))
    assert.equal(game(gamble.art), auto(gamble.art))
    const old = auto.forFormats(original, original)
    assert.equal(old(gamble.art), printArt('01050', locale))
    assert.equal(old(fullArt(gamble.art)), fullArt(printArt('01050', locale)))
    const pin = artworkFor([], false, locale, { sure_gamble: gamble.code, hedge_fund: '01050' })
    assert.equal(pin.forFormats(original, original)(gamble.art), game(gamble.art))
    assert.equal(pin.forFormats(original, original)(hedge.art), old(hedge.art))
    assert.equal(old(''), '')
    assert.equal(old('/hidden'), '/hidden')
  }
})

test('a match or replay ignores viewer pins and nested deck scopes in every language', () => {
  const gamble = cards.sure_gamble
  const hedge = cards.hedge_fund
  for (const locale of ['en', ...translated] as const) {
    const viewer = artworkFor([], false, locale, { sure_gamble: '30030', hedge_fund: '01110' })
    const match = viewer.forMatch('standard', original, { sure_gamble: '20056' })
    assert.ok(match.locked)
    assert.equal(match(gamble.art), printArt('20056', locale))
    assert.equal(match(hedge.art), printArt(hedge.code, locale))
    assert.equal(match(fullArt(gamble.art)), fullArt(printArt('20056', locale)))
    assert.equal(match.forFormats!(original, 'standard'), match)
    assert.equal(match.withPrintings!({}), match)
    const legacy = viewer.forMatch('standard', original)
    assert.equal(legacy(gamble.art), printArt('01050', locale))
    assert.equal(legacy(hedge.art), printArt(hedge.code, locale))
    assert.equal(match('/hidden'), '/hidden')
  }
})
