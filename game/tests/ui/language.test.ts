import { readFileSync } from 'node:fs'
import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import gameTitles from '../../data/gameTitles.json' with { type: 'json' }
import printedTitles from '../../data/printedTitles.json' with { type: 'json' }
import translatedArt from '../../data/translatedArt.json' with { type: 'json' }
import translations from '../../data/translations.json' with { type: 'json' }
import { fullArt, previewTranslation } from '../../ui/cards/cardArt.ts'
import { artworkFor } from '../../ui/cards/artwork.ts'
import { identityName } from '../../ui/cards/names.ts'
import { cardLanguage } from '../../ui/i18n/cards.ts'
import { preferredLocale, translated } from '../../ui/i18n/messages.ts'
import { proseTranslator, type Catalog } from '../../ui/i18n/prose.ts'
import { language as createLanguage } from '../../ui/i18n/translator.ts'
import { localizedLog, logCaption } from '../../ui/i18n/log.ts'
import { parseLog } from '../../ui/table/logText.ts'
import { text } from '../../ui/symbols.ts'

function pack(locale: typeof translated[number]) {
  const catalog: Catalog = JSON.parse(readFileSync(new URL('../../data/languages/' + locale + '.json', import.meta.url), 'utf8'))
  return createLanguage(locale, catalog)
}

test('An explicit language wins over browser preferences, including regional Chinese scripts', () => {
  assert.equal(preferredLocale('en', ['fr-CA']), 'en')
  assert.equal(preferredLocale('missing', ['bad_tag', 'fi', 'pt-BR']), 'pt')
  assert.equal(preferredLocale(null, ['zh-HK']), 'zh-Hant')
  assert.equal(preferredLocale(null, ['zh-TW']), 'zh-Hant')
  assert.equal(preferredLocale(null, ['zh-Hans-TW']), 'zh-Hans')
  assert.equal(preferredLocale(null, ['zh']), 'zh-Hans')
  assert.equal(preferredLocale(null, ['sv-SE']), 'en')
})

test('Match has distinct meanings for games, psi bids and trace payments', () => {
  for (const lang of [createLanguage('en'), createLanguage('fr')]) {
    assert.equal(lang.phrase('Match', 'Bids match'), 'Match')
    assert.equal(lang.phrase('Match', 'Match trace strength'), 'Match')
    assert.equal(lang.phrase('Differ', 'Bids differ'), 'Differ')
  }
  const fr = pack('fr')
  assert.equal(fr.t('Match'), 'Partie')
  assert.equal(fr.phrase('Match', 'Bids match'), 'Mises identiques')
  assert.equal(fr.phrase('Match', 'Match trace strength'), 'Égaliser')
  assert.equal(fr.phrase('Differ', 'Bids differ'), 'Mises différentes')
})

test('List counts follow the locale’s plural categories and counting words', () => {
  const ru = createLanguage('ru')
  const pl = createLanguage('pl')
  assert.equal(ru.quantity(21, 'card'), '21 карта')
  assert.equal(pl.quantity(21, 'card'), '21 kart')
  assert.equal(pl.quantity(22, 'card'), '22 karty')
  assert.equal(ru.quantity(12, 'card'), '12 карт')
  assert.equal(createLanguage('ko').quantity(3, 'deck'), '덱 3개')
  assert.equal(createLanguage('zh-Hant').quantity(2, 'identity'), '2個身分')
})

test('Spoken symbols use the selected language without reinterpreting the surrounding caption', () => {
  const fr = pack('fr')
  const caption = 'Match · 1[credit] · [click][click] · 3₡ · [link]'
  assert.equal(pack('ru').text('21₡ · [click][click] · −5₡'), '21 кредит · 2 клика · −5 кредитов')
  assert.equal(pack('pl').text('2[mu] · 12₡'), '2 jednostki pamięci · 12 kredytów')
  assert.equal(fr.text(caption), 'Match · 1 crédit · 2 clics · 3 crédits · Liaison')
  assert.equal(createLanguage('en').text(caption), 'Match · 1 credit · 2 clicks · 3 credits · link')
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
  assert.equal(fr.title({ id: earth.id, face: 1 }), 'Station Terrestre')
  const ru = pack('ru')
  assert.equal(ru.card(earth).title, 'Наземная станция: Штаб-квартира SEA')
  assert.equal(previewTranslation(earth.art, ru)?.title, ru.card(earth).title)
  assert.equal(previewTranslation(fullArt(earth.faces[0].art), ru)?.title, 'Наземная станция: Подъём на орбиту')
  assert.equal(previewTranslation(artworkFor([], false, 'fr')(earth.art), pack('fr')), undefined)
  assert.equal(previewTranslation('', ru), undefined)
  assert.equal(previewTranslation(earth.art, createLanguage('en')), undefined)
  assert.equal(cardLanguage('en').card(original), original)
  assert.equal(original.title, 'Hedge Fund')
  assert.notEqual(original.text, local.text)
})

test('Every face has exactly one title source and follows the localized printing when available', () => {
  const sheets: Record<string, Record<string, string>> = printedTitles
  const titles: Record<string, Record<string, string>> = gameTitles
  const publisher: Record<string, Record<string, { title?: string; text?: string; alias?: string }>> = translations
  for (const locale of translated) {
    const language = pack(locale)
    assert.deepEqual(Object.keys(sheets[locale]).sort(), Object.keys(translatedArt[locale]).sort())
    const missing = new Set(Object.keys(titles[locale] ?? {}))
    for (const card of Object.values(cards)) {
      const local = language.card(card)
      for (const [i, face] of [card, ...card.faces].entries()) {
        const key = card.code + (i ? '/' + i : '')
        const title = i ? local.faces[i - 1].title : local.title
        const supplied = titles[locale]?.[key]
        const sources = [sheets[locale][key], publisher[locale][key]?.title, supplied].filter(Boolean)
        assert.ok(title.trim())
        assert.deepEqual(sources, [title], locale + ' ' + key)
        missing.delete(key)
        assert.equal(language.title({ id: card.id, face: i }), title)
        assert.equal(language.names(face.title), title)
      }
    }
    assert.deepEqual([...missing], [], locale)
  }
})

test('Compact labels keep corporate identity subtitles across the workshop and match views', () => {
  for (const locale of translated) {
    const { card } = cardLanguage(locale)
    for (const c of Object.values(cards).filter(c => c.type === 'identity')) {
      const printed = card(c).title
      assert.equal(identityName(printed), identityName(printed, c.title), locale + ' ' + c.id)
    }
  }
  const zh = cardLanguage('zh-Hant')
  assert.equal(identityName(zh.card(cards.haas_bioroid_precision_design).title), '精密設計')
  assert.equal(identityName(zh.card(cards.earth_station_sea_headquarters).title), '地球轉運站')
})

test('Printed titles, short references and alternate faces resolve without changing canonical card data', () => {
  const zh = pack('zh-Hant')
  assert.equal(zh.card(cards.carpe_diem).title, '把握良機')
  assert.equal(zh.card(cards.carpe_diem).alias, '把握時機')
  assert.equal(zh.card(cards.b_1001).title, 'B-1001')
  assert.equal(pack('es').card(cards.colossus).title, 'Colossus')
  const earth = cards.earth_station_sea_headquarters
  const reverse = zh.card(earth).faces[0]
  assert.equal(reverse.title, '地球轉運站: 步上環繞軌道')
  assert.equal(zh.title({ id: earth.id, face: 1 }), reverse.title)
  assert.notEqual(reverse.text, earth.faces[0].text)
  assert.equal(zh.card({ ...earth, faces: [] }).faces.length, 0)
  assert.equal(zh.names('Earth Station · Built to Last · 《Boomerang》'), '地球轉運站 · 建造不朽 · 《迴力鏢》')
  assert.equal(zh.names('Lat · Later'), '萊特 · Later')
  assert.equal(zh.names('René “Loup” Arcemont'), '吼涅·「野狼」·奧斯蒙')
  assert.equal(zh.card(cards.boomerang).title, '迴力鏢')
  assert.match(zh.card(cards.boomerang).text, /迴力鏢/)
  assert.equal(zh.card(cards.heist_hardware_capacitor).title, zh.t('Capacitor'))
  assert.equal(zh.card(cards.capacitor).title, '電容')
  assert.equal(earth.faces[0].title, 'Earth Station: Ascending to Orbit')
})

test('The inspector keeps the printed name but identifies updated translations of older rules', () => {
  const zh = pack('zh-Hans')
  const printing = cardLanguage('zh-Hans')
  for (const original of [cards.cerebral_overwriter, cards.colossus, cards.false_lead]) {
    const previous = printing.card(original)
    const current = zh.card(original)
    assert.equal(current.title, previous.title)
    assert.equal(previous.gameTranslation, false)
    assert.equal(current.gameTranslation, true)
    assert.notEqual(current.text, previous.text)
    assert.equal(current.text, zh.t(original.text))
  }
  assert.match(zh.card(cards.cerebral_overwriter).text, /推进.*\n.*已安装/)
  assert.equal(zh.card(cards.hedge_fund).gameTranslation, false)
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
  const { caption: format, title } = pack('fr')
  assert.equal(title({}), 'Face cachée')
  assert.equal(format('Access End of the Line', 'end_of_the_line'), 'Accès Terminus')
  assert.equal(format('Install Capacitor → Server 8 · 2₡', 'capacitor'), 'Installer Condensateur → Serveur 8 · 2₡')
  assert.equal(pack('de').caption('Install Capacitor → HQ', 'capacitor'), 'Kondensator installieren → HQ')
  assert.equal(format('Play Hedge Fund 5₡ · 2 clicks', 'hedge_fund'), "Jouer Fonds d'Investissement 5₡ · Clics 2")
  assert.equal(format('Play Hedge Fund 5₡'), 'Play Hedge Fund 5₡')
  assert.equal(format('Trash Hedge Fund at no cost', 'hedge_fund'), 'Trash Hedge Fund at no cost')
  assert.equal(format('Install · X₡'), 'Installer · X₡')
  assert.equal(text('+1 crédit · 2 crèdits · 3 cr'), '+1 crédit · 2 crèdits · 3 credits')
})

test('Localized log captions require a public card or server slot and preserve the original event', () => {
  const language = createLanguage('es')
  const play = parseLog('corp plays Hedge Fund').parts
  assert.equal(play.map((_, i) => logCaption(play, i, language)).join(''), 'Corp · Jugar Fondos de Riesgo')
  assert.equal(play.map(p => p.text).join(''), 'Corp plays Hedge Fund')
  const hidden = parseLog('Corp installs ice protecting HQ').parts
  assert.equal(hidden.map((_, i) => logCaption(hidden, i, language)).join(''), 'Corp installs ice protecting HQ')
})

test('Message arguments remain literal after reordering, including in the English fallback', () => {
  const name = '$& $$ $1 {n}'
  const key = '{name} picked {n} · {name} {launch}'
  const values = { name, n: 0 }
  const fr = createLanguage('fr', { [key]: '{n} · {name} et {name} {launch}' })
  assert.equal(fr.t(key, values), '0 · ' + name + ' et ' + name + ' {launch}')
  for (const locale of ['en', 'fr'] as const)
    assert.equal(createLanguage(locale).t(key, values), name + ' picked 0 · ' + name + ' {launch}')
})

test('Multiline card rules retain blank lines and spaces while whole rulings take precedence', () => {
  const { t } = createLanguage('fr', { 'First ': 'Un ', Second: 'Deux', 'First \nSecond': 'Ensemble' })
  assert.equal(t('First \n\nSecond'), 'Un \n\nDeux')
  assert.equal(t('First \nSecond'), 'Ensemble')
})

test('A prompt can move amounts and targets but cannot drop, duplicate or invent a cost', () => {
  const t = proseTranslator({
    'Pay {0}': 'Payer {0}',
    'Pay {0}₡ to rez {1}?': 'Activer {1} pour {0}₡ ?',
    'Pay {0}₡ · Breach {1} instead': 'Accéder à {1} à la place · Payer {0}₡',
    'Lose {0} to draw {1}': 'Piocher {1}',
    'Spend {0} to bypass {1}': 'Dépenser {0} et {0}',
    'Remove {0}': 'Retirer {1}',
    'Pay {cost} to draw': 'Piocher',
    'Run {0}': 'Pirater {0}',
    'Install{0}': 'Installer{0}',
  }, s => s === 'HQ' ? 'QG' : s)
  assert.equal(t('Pay {cost} to draw', { cost: '2₡' }), 'Pay 2₡ to draw')
  assert.equal(t('Spend {0} to bypass {1}', { 0: 3, 1: 1 }), 'Spend 3 to bypass 1')
  assert.equal(t('Pay 12₡ to rez Brân 1.0?'), 'Activer Brân 1.0 pour 12₡ ?')
  assert.equal(t('Pay 2₡ · Breach HQ instead'), 'Accéder à QG à la place · Payer 2₡')
  assert.equal(t('Run HQ · Pay 1₡'), 'Pirater QG · Payer 1₡')
  assert.equal(t('Install 2₡'), 'Installer 2₡')
  assert.equal(t('Installed in HQ'), 'Installed in HQ')
  for (const source of ['Lose 2 to draw 3', 'Spend 3 to bypass 1', 'Remove 5', 'Missing effect 10₡'])
    assert.equal(t(source), source)
})

test('Each language keeps printed costs and public log links without revealing hidden cards', () => {
  const played = parseLog('Corp rezzes Palisade for 3 credits').parts
  const hidden = parseLog('Corp installs ice protecting HQ').parts
  for (const locale of translated) {
    const language = pack(locale)
    const { t } = language
    const effect = 'Ice −1 strength · spend a virus'
    const automatic = localizedLog(parseLog(effect + ' · Tithe').parts, language)
    assert.equal(automatic[0].text, t(effect))
    assert.equal(automatic.at(-1)?.id, 'tithe')
    const visible = localizedLog(played, language)
    assert.equal(visible.find(p => p.kind === 'card')?.id, 'palisade')
    assert.match(visible.find(p => p.kind === 'credits')!.text, /3/)
    const safe = localizedLog(hidden, language)
    assert(!safe.some(p => p.kind === 'card' || p.id))
    assert.notEqual(safe.map(p => p.text).join(''), 'Corp installs ice protecting HQ')
    assert.equal(safe.find(p => p.kind === 'server')?.text, t('HQ'))
    // Some published printings spell out numbers or express a condition
    // differently. Check the game's current rules independently of the print.
    const marks = (s: string) => s.match(/\[[\w-]+\]|\d+|[→•♦]/g)?.sort() ?? []
    for (const card of Object.values(cards)) {
      if (card.set === 'heist') continue
      for (const face of [card, ...card.faces]) {
        const label = locale + ' ' + face.title
        const current = t(face.text)
        assert.notEqual(current, face.text, label)
        assert.deepEqual(marks(current), marks(face.text), label)
        assert.equal(current.split('\n').length, face.text.split('\n').length, label)
      }
      assert.notEqual(language.card(card).text, card.text, locale + ' ' + card.id)
    }
  }
  assert.equal(played.map(p => p.text).join(''), 'Corp rezzes Palisade for 3 credits')
})
