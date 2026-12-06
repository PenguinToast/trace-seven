import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { artworkFor } from '../../ui/cards/artwork.ts'
import { actionCaption, cardLanguage } from '../../ui/i18n/cards.ts'
import { table } from '../../ui/i18n/table.ts'
import { common } from '../../ui/i18n/common.ts'
import { preferredLocale, translated, translator } from '../../ui/i18n/messages.ts'
import { logCaption } from '../../ui/i18n/log.ts'
import { parseLog } from '../../ui/table/logText.ts'
import { text } from '../../ui/symbols.ts'

test('An explicit language wins over browser preferences, including regional Chinese scripts', () => {
  assert.equal(preferredLocale('en', ['fr-CA']), 'en')
  assert.equal(preferredLocale('missing', ['bad_tag', 'fi', 'pt-BR']), 'pt')
  assert.equal(preferredLocale(null, ['zh-HK']), 'zh-Hant')
  assert.equal(preferredLocale(null, ['zh-TW']), 'zh-Hant')
  assert.equal(preferredLocale(null, ['zh-Hans-TW']), 'zh-Hans')
  assert.equal(preferredLocale(null, ['zh']), 'zh-Hans')
  assert.equal(preferredLocale(null, ['sv-SE']), 'en')
})

test('Seats resolve the same card independently without exposing a hidden or different face', () => {
  const original = cards.hedge_fund
  const fr = cardLanguage('fr')
  const local = fr.card(original)
  assert.equal(local.title, "Fonds d'Investissement")
  assert.equal(local.text, 'Gagnez 9[credit].')
  assert.equal(fr.title({ id: original.id, title: original.title }), local.title)
  assert.equal(fr.title({ id: original.id, title: 'Unknown card' }), 'Unknown card')
  assert.equal(fr.title({}), 'Facedown')
  const earth = cards.earth_station_sea_headquarters
  assert.notEqual(fr.title(earth), earth.title)
  assert.equal(fr.title({ id: earth.id, face: 1 }), earth.faces[0].title)
  assert.equal(cardLanguage('ru').card(earth), earth)
  assert.equal(cardLanguage('en').card(original), original)
  assert.equal(original.title, 'Hedge Fund')
  assert.notEqual(original.text, local.text)
})

test('Localized stock covers System Gateway in each language and resolves alternate faces separately', () => {
  const gateway = Object.values(cards).filter(c => c.set === 'system_gateway')
  assert(gateway.length)
  for (const locale of translated) {
    const art = artworkFor([], false, locale)
    for (const card of gateway) assert.equal(art(card.art), '/translations/' + locale + '/' + card.code + '.webp')
    assert.equal(art('/unrelated.webp'), '/unrelated.webp')
  }
  const earth = cards.earth_station_sea_headquarters
  const de = artworkFor([], false, 'de')
  assert.equal(de(earth.art), '/translations/de/26120.webp')
  assert.equal(de(earth.faces[0].art), '/translations/de/26120-1.webp')
  assert.equal(artworkFor([], false, 'ru')(earth.art), earth.art)
})

test('Only known action slots are translated and localized words cannot become legacy credit symbols', () => {
  const t = translator('fr', { ...common, ...table })
  const format = (value: string, id?: string) => actionCaption(value, id, t, cardLanguage('fr').card)
  assert.equal(format('Play Hedge Fund 5₡ · 2 clicks', 'hedge_fund'), "Jouer Fonds d'Investissement 5₡ · Clics 2")
  assert.equal(format('Play Hedge Fund 5₡'), 'Play Hedge Fund 5₡')
  assert.equal(format('Trash Hedge Fund at no cost', 'hedge_fund'), 'Trash Hedge Fund at no cost')
  assert.equal(format('Install · X₡'), 'Installer · X₡')
  assert.equal(text('+1 crédit · 2 crèdits · 3 cr'), '+1 crédit · 2 crèdits · 3 credits')
})

test('Localized log captions require a public card or server slot and preserve the original event', () => {
  const language = { locale: 'es', t: translator('es', { ...common, ...table }), ...cardLanguage('es') }
  const play = parseLog('corp plays Hedge Fund').parts
  assert.equal(play.map((_, i) => logCaption(play, i, language)).join(''), 'Corp · Jugar Fondos de Riesgo')
  assert.equal(play.map(p => p.text).join(''), 'Corp plays Hedge Fund')
  const hidden = parseLog('Corp installs ice protecting HQ').parts
  assert.equal(hidden.map((_, i) => logCaption(hidden, i, language)).join(''), 'Corp installs ice protecting HQ')
})
