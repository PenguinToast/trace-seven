import { pack } from './languagePack.ts'
import { historicalPrint } from '../../historicalPrints.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { cards, generatedIds, printedFace } from '../../catalog.ts'
import gameTitles from '../../data/gameTitles.json' with { type: 'json' }
import printedTitles from '../../data/printedTitles.json' with { type: 'json' }
import translatedArt from '../../data/translatedArt.json' with { type: 'json' }
import translations from '../../data/translations.json' with { type: 'json' }
import { fullArt, previewTranslation } from '../../ui/cards/cardArt.ts'
import { artworkFor } from '../../ui/cards/artwork.ts'
import { identityName, originalIdentityName, titleMessage } from '../../ui/cards/names.ts'
import { cardLanguage } from '../../ui/i18n/cards.ts'
import { preferredLocale, translated } from '../../ui/i18n/messages.ts'
import { cardAlias, cardName, english, joinMessages, msg, named, validMessageData } from '../../engine/messages.ts'
import { language as createLanguage } from '../../ui/i18n/translator.ts'
import { displayLog } from '../../ui/i18n/log.ts'
import { legacyLog } from '../../engine/legacyLog.ts'
import { damageCalculationMessage } from '../../ui/table/damageCalculation.ts'
import { resourceLabel } from '../../ui/table/feedbackText.ts'
import { text } from '../../ui/symbols.ts'
import { changeClicks, compactLog, gain, restoreLog } from '../../engine/logMessages.ts'

test('Reboot names follow the edition without changing the design linked by a choice or log', () => {
  const original = cards.account_siphon, patch = cards.reboot_account_siphon
  const biotech = cards.reboot_jinteki_biotech_life_imagined
  for (const mixed of [createLanguage('en'), pack('de')]) {
    const reboot = mixed.withRebootNames()
    const title = mixed.card(original).title
    assert.equal(reboot.card(patch).title, title)
    assert.equal(reboot.card(patch).text, mixed.card(patch).text)
    assert.equal(reboot.printedTitle(patch), mixed.printedTitle(patch))
    assert.deepEqual(reboot.parts(cardName(patch)), [{ kind: 'card', id: patch.id, text: title }])
    assert.deepEqual(reboot.parts(cardName(original)), [{ kind: 'card', id: original.id, text: title + ' (FFG)' }])
    assert.equal(mixed.title(patch), title + ' (Reboot)')
    assert.equal(mixed.card(original).title, title)
    const reverse = reboot.card(biotech).faces[0]
    assert.equal(reverse.title, mixed.card(cards.jinteki_biotech_life_imagined).faces[0].title)
    assert.equal(reboot.translate(cardName(printedFace(biotech, 1))), reverse.title)
    const kate = cards.reboot_kate_mac_mccaffrey_digital_tinker
    const short = identityName(reboot.title(kate), kate)
    assert.equal(reboot.translate(cardAlias(originalIdentityName(kate.title))), short)
    assert.equal(identityName(reboot.title(cards.kate_mac_mccaffrey_digital_tinker)), short + ' (FFG)')
  }
  const de = pack('de').withRebootNames()
  assert.equal(de.title(cards.reboot_cloak), 'Umhang (Cloak)')
  assert.equal(de.title(cards.cloak), 'Umhang (Cloak) (FFG)')
})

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
  assert.equal(createLanguage('zh-Hant').quantity(2, 'identity'), '2張身分牌')
})

test('Recorded amounts, spoken symbols and puzzle costs agree on the numeric form', () => {
  const ru = pack('ru')
  const pl = pack('pl')
  for (const [n, expected] of [[2, '2 клика'], [11, '11 кликов'], [21, '21 клик']] as const) {
    const message = changeClicks('corp', n)
    const log = displayLog({ kind: 'economy', message, raw: '' }, ru)
    assert.equal(ru.quantity(n, 'click'), expected)
    assert.equal(ru.inline('{n} clicks', { n }).join(''), expected)
    assert.equal(ru.text(n + '[click]'), expected)
    assert.equal(log.find(p => p.kind === 'clicks')?.text, expected)
    assert.equal(log.map(p => p.text).join(''), ru.translate(message))
  }
  assert.ok(pl.translate(gain('runner', 21)).includes('21 kredytów'))
  assert.ok(pl.translate(gain('runner', 22)).includes('22 kredyty'))
  assert.equal(pack('fr').quantity(0, 'click'), '0 clic')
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
  assert.equal(fr.title({ uid: 'copy', id: original.id, title: original.title }), local.title)
  assert.equal(fr.title({ uid: 'copy', id: original.id, title: 'Unknown card' }), 'Unknown card')
  assert.equal(fr.title({ uid: 'hidden' }), 'Facedown')
  const earth = cards.earth_station_sea_headquarters
  assert.notEqual(fr.title(earth), earth.title)
  assert.equal(fr.title(earth), 'Station Terrestre (Earth Station: SEA Headquarters)')
  assert.equal(fr.title({ id: earth.id, face: 1 }), 'Station Terrestre (Earth Station: Ascending to Orbit)')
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

test('Each translated face has one title source and preserves costs and symbols in the current rules', () => {
  const marks = (s: string) => s.match(/\[[\w-]+\]|\d+|[→•♦]/g)?.sort() ?? []
  // Historical translations can spell out numbers and reorder clauses.
  // Credit amounts, memory units and ability symbols still carry rules.
  const icons = (s: string) =>
    s.replaceAll('↳', '[subroutine]')
      .match(/(?:\d+|X)\s*\[(?:credit|recurring-credit|mu)\]|\[[a-z-]+\]/g)
      ?.map(mark => mark.replace(/\s/g, '')).sort() ?? []
  const sheets: Record<string, Record<string, string>> = printedTitles
  const titles: Record<string, Record<string, string>> = gameTitles
  const publisher: Record<string, Record<string, { title?: string; text?: string; alias?: string }>> = translations
  for (const locale of translated) {
    const language = pack(locale)
    const stock: Record<string, string> = translatedArt[locale]
    const art = artworkFor([], false, locale)
    const missing = new Set(Object.keys(titles[locale] ?? {}))
    for (const card of Object.values(cards)) {
      const local = language.card(card)
      if (card.set !== 'heist' && /[a-z]/i.test(card.text.replace(/\[[^\]]+\]/g, ''))) assert.notEqual(local.text, card.text, locale + ' ' + card.id)
      for (const [i, face] of [card, ...card.faces].entries()) {
        const key = card.code + (i ? '/' + i : '')
        const generated = historicalPrint(locale, key)
        if (generated && generatedIds.has(card.id)) {
          const field = (name: string) => language.catalog['local/' + key + '/' + name] ?? language.catalog['print/' + key + '/' + name]
          assert.equal(art(face.art), generated)
          assert.equal(fullArt(generated), historicalPrint(locale, key, true))
          assert.ok(field('title')?.trim(), locale + ' ' + key)
          const localized = i ? local.faces[i - 1] : local
          assert.equal(language.printedTitle(card, i), field('title'))
          assert.equal(localized.title, language.title({ id: card.id, face: i }))
          assert.equal(localized.text, field('text') ?? '')
          assert.deepEqual(icons(localized.text), icons(face.text), locale + ' ' + key)
          continue
        }
        assert.ok(stock[key], locale + ' ' + key)
        assert.equal(art(face.art), generated ?? stock[key])
        if (generated) assert.equal(local.text, language.rules(face.text))
        const title = i ? local.faces[i - 1].title : local.title
        const supplied = titles[locale]?.[key]
        const sources = [sheets[locale][key], publisher[locale][key]?.title, supplied].filter(Boolean)
        assert.ok(title.trim())
        assert.deepEqual(sources, [language.printedTitle(card, i)], locale + ' ' + key)
        missing.delete(key)
        assert.equal(language.title({ id: card.id, face: i }), title)
        assert.equal(language.names(face.title), title)
        // Older printings may spell out numbers. Compare the current rules separately.
        if (card.set === 'heist') continue
        const label = locale + ' ' + face.title
        const current = language.rules(face.text)
        assert.notEqual(current, face.text, label)
        assert.deepEqual(marks(current), marks(face.text), label)
        assert.equal(current.split('\n').length, face.text.split('\n').length, label)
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
      assert.equal(identityName(printed), identityName(printed, c), locale + ' ' + c.id)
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
  assert.equal(zh.card(cards.heist_hardware_capacitor).title, zh.t('Reserve Cell'))
  assert.equal(zh.card(cards.capacitor).title, '電容')
  assert.equal(earth.faces[0].title, 'Earth Station: Ascending to Orbit')
})

test('Old Heist captions round-trip unchanged while links and labels distinguish the renamed systems', () => {
  const ja = pack('ja')
  for (const [key, title] of [
    ['afterimage', 'Afterimage'], ['capacitor', 'Capacitor'], ['slipstream', 'Slipstream'], ['salvage', 'Salvage'],
  ]) {
    for (const form of ['agenda', 'contract', 'hardware', 'upgrade']) {
      const id = `heist_${form}_${key}`
      const print = cards[id]
      const old = named('@card', { 0: title, id })
      const saved = { kind: 'other' as const, raw: title, message: old }
      assert.deepEqual(restoreLog(compactLog(saved)), saved)
      const expected = { kind: 'card', id, text: ja.card(print).title }
      assert.deepEqual(ja.parts(old), [expected])
      assert.deepEqual(ja.parts(cardName(print)), [expected])
      assert.deepEqual(titleMessage({ uid: 'copy', id, title }), cardName(print))
      assert.equal(ja.title({ uid: 'copy', id, title }), expected.text)
      const systems = new Map([[title, id], [print.title, id]])
      assert.deepEqual(ja.parts(cardAlias(title), systems), [expected])
      if (!cards[key]) {
        // A bare system name cannot identify which of its four forms to link.
        assert.deepEqual(ja.parts(cardAlias(title)), [{ kind: 'text', text: expected.text }])
        continue
      }
      const constructed = { kind: 'card', id: key, text: ja.card(cards[key]).title }
      assert.notEqual(expected.text, constructed.text)
      assert.deepEqual(ja.parts(cardAlias(title)), [constructed])
      assert.deepEqual(ja.parts(cardName(cards[key]), systems), [constructed])
    }
  }
  assert.equal(validMessageData(named('@card', { 0: 'Afterimage', id: 'heist_agenda_capacitor' })), false)
  assert.equal(validMessageData(named('@card', { 0: 'Capacitor', id: 'heist_hardware_capacitor', face: 1 })), false)
})

test('The inspector keeps the printed name but identifies updated translations of older rules', () => {
  const zh = pack('zh-Hans')
  const printing = createLanguage('zh-Hans')
  for (const original of [cards.cerebral_overwriter, cards.colossus, cards.false_lead]) {
    const previous = printing.card(original)
    const current = zh.card(original)
    assert.equal(current.title, previous.title)
    assert.equal(previous.text, original.text)
    assert.equal(previous.gameTranslation, false)
    assert.equal(current.gameTranslation, true)
    assert.notEqual(current.text, previous.text)
    assert.equal(current.text, zh.rules(original.text))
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
  assert.equal(artworkFor([], false, 'ru')(earth.art), '/translations/ru/26120.webp')
})

test('Only known action slots are translated and localized words cannot become legacy credit symbols', () => {
  const { translate, t, title } = pack('fr')
  assert.equal(title({ uid: 'hidden' }), 'Face cachée')
  assert.equal(translate(msg('Access {0}', cardAlias('End of the Line'))), 'Accès Terminus')
  assert.equal(translate(msg('Play {0}', cardAlias('Hedge Fund'))), "Jouer Fonds d'Investissement")
  assert.equal(t('Play Hedge Fund 5₡'), 'Play Hedge Fund 5₡')
  assert.equal(translate(msg('@legacy', 'Play Hedge Fund 5₡')), 'Play Hedge Fund 5₡')
  assert.equal(text('+1 crédit · 2 crèdits · 3 cr'), '+1 crédit · 2 crèdits · 3 credits')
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
  const { rules: t } = createLanguage('fr', { 'First ': 'Un ', Second: 'Deux', 'First \nSecond': 'Ensemble' })
  assert.equal(t('First \n\nSecond'), 'Un \n\nDeux')
  assert.equal(t('First \nSecond'), 'Ensemble')
})

test('A prompt can move amounts and targets but cannot drop, duplicate or invent a cost', () => {
  const { t } = createLanguage('fr', {
    'Pay {0}': 'Payer {0}',
    'Pay {0}₡ to rez {1}?': 'Activer {1} pour {0}₡ ?',
    'Pay {0}₡ · Breach {1} instead': 'Accéder à {1} à la place · Payer {0}₡',
    'Lose {0} to draw {1}': 'Piocher {1}',
    'Spend {0} to bypass {1}': 'Dépenser {0} et {0}',
    'Remove {0}': 'Retirer {1}',
    'Pay {cost} to draw': 'Piocher',
    'Run {0}': 'Pirater {0}',
    'Install{0}': 'Installer{0}',
  })
  assert.equal(t('Pay {cost} to draw', { cost: '2₡' }), 'Pay 2₡ to draw')
  assert.equal(t('Spend {0} to bypass {1}', { 0: 3, 1: 1 }), 'Spend 3 to bypass 1')
  assert.equal(t('Pay {0}₡ to rez {1}?', { 0: 12, 1: 'Brân 1.0' }), 'Activer Brân 1.0 pour 12₡ ?')
  assert.equal(t('Pay {0}₡ · Breach {1} instead', { 0: 2, 1: 'QG' }), 'Accéder à QG à la place · Payer 2₡')
  assert.equal(t('Run HQ · Pay 1₡'), 'Run HQ · Pay 1₡')
  assert.equal(t('Install 2₡'), 'Install 2₡')
  assert.equal(t('Installed in HQ'), 'Installed in HQ')
  for (const source of ['Lose 2 to draw 3', 'Spend 3 to bypass 1', 'Remove 5', 'Missing effect 10₡'])
    assert.equal(t(source), source)
})

test('Translated effects and logs keep printed subroutines, costs and public links without revealing hidden cards', () => {
  const play = legacyLog('corp plays Hedge Fund')
  assert.equal(displayLog(play, pack('es')).map(p => p.text).join(''), 'La Corp juega Fondos de Riesgo')
  assert.equal(play.raw, 'corp plays Hedge Fund')
  const played = legacyLog('Corp rezzes Palisade for 3 credits')
  const hidden = legacyLog('Corp installs ice protecting HQ')
  for (const locale of translated) {
    const language = pack(locale)
    const { t } = language
    const rule = 'Give the Runner 1 tag. Trash this ice.'
    const printed = language.t('[subroutine] ' + rule).replace(/^\[subroutine\]\s*/, '')
    assert.notEqual(printed, rule, locale)
    assert.equal(language.translate(msg('↳ {0}', msg(rule))), '↳ ' + printed, locale)
    const effect = 'Ice −1 strength · spend a virus'
    assert.equal(language.translate(joinMessages([cardAlias('Leech'), msg(effect)])), language.card(cards.leech).title + ' · ' + language.t(effect), locale)
    const automatic = displayLog(legacyLog(effect + ' · Tithe'), language)
    assert.equal(automatic.slice(0, -1).map(p => p.text).join(''), t(effect) + ' · ')
    assert.equal(automatic.at(-1)?.id, 'tithe')
    const visible = displayLog(played, language)
    assert.equal(visible.find(p => p.kind === 'card')?.id, 'palisade')
    assert.match(visible.find(p => p.kind === 'credits')!.text, /3/)
    const safe = displayLog(hidden, language)
    assert(!safe.some(p => p.kind === 'card' || p.id))
    assert.notEqual(safe.map(p => p.text).join(''), 'Corp installs ice protecting HQ')
    assert.equal(safe.find(p => p.kind === 'server')?.text, t('HQ'))
  }
  assert.equal(played.raw, 'Corp rezzes Palisade for 3 credits')
})

test('Optional run consequences and receipts keep their prices, copy numbers and payment source', () => {
  const lang = pack('zh-Hant')
  const question = msg('Run {0} again for free?', msg('Archives'))
  const warning = msg('Bypass {0} if you encounter it again.', cardAlias('Kessleroid'))
  assert.doesNotMatch(lang.translate(question), /[a-zA-Z]|\{\d+\}/)
  assert.equal(lang.translate(joinMessages([question, warning], ' ')), lang.translate(question) + ' ' + lang.translate(warning))
  const payment = resourceLabel({
    side: 'runner', kind: 'storedCredits', source: 'Install', reason: 'paid', amount: -2, bank: 'Sure Gamble #2',
    bankMessage: msg('{0} #{1}', cardAlias('Sure Gamble'), 2),
  }, false, lang)
  assert.ok(payment.includes('−2₡'))
  assert.ok(payment.includes(lang.card(cards.sure_gamble).title + ' #2'))
  const formula = damageCalculationMessage({
    kind: 'damage', type: 'net', amount: 2, lethal: false, lost: [],
    formula: { base: 1, bonus: 3, reason: 'power spent' },
  })!
  assert.equal(english(formula), '1 base + 3 from power spent − 2 prevented')
  assert.deepEqual(lang.translate(formula).match(/\d+|[+−]/g), ['1', '+', '3', '−', '2'])
  assert.doesNotMatch(lang.translate(formula), /[a-zA-Z]/)
})
