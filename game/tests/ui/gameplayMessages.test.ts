import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import {
  choiceLabel, gainedTypes, iceKinds, lycianSets, pumpCounters, stealthChanges, trashTypes, type ChoiceMessage,
} from '../../engine/gameplayMessages.ts'
import { cardName, english, labeled, msg } from '../../engine/messages.ts'
import { displayLog } from '../../ui/i18n/log.ts'
import { legacyLog } from '../../engine/legacyLog.ts'
import { legacyMessage } from '../../engine/legacyMessages.ts'
import { translated } from '../../ui/i18n/messages.ts'
import { language } from '../../ui/i18n/translator.ts'
import { breakerPairs } from '../../ui/table/breakerPairs.ts'
import { breakerAdvice, lessonAdvice } from '../../ui/table/discardAdvice.ts'
import { parseLog } from '../../ui/table/logText.ts'

const corp = Object.values(cards).filter(c => c.side === 'corp')
const prices = new Set(corp.flatMap(c => c.cost === null ? [] : [c.cost]))

for (const locale of translated) {
  test(locale + ' keeps generated choices, public log links and recorded decisions consistent', () => {
    const pack = JSON.parse(readFileSync(new URL('../../data/languages/' + locale + '.json', import.meta.url), 'utf8'))
    const lang = language(locale, pack)
    const { title, caption } = lang
    // A fallback in both the menu and replay must still fail the check.
    const t: typeof lang.t = (key, values) => {
      if (key.includes('{')) assert.ok(pack[key], key)
      return lang.t(key, values)
    }
    const liveAndReplay = (message: ChoiceMessage, expected: string) => {
      const { label } = choiceLabel(message)
      assert.equal(caption(label, undefined, message), expected, label)
      assert.equal(caption(label), expected, label)
      assert.equal(lang.translate(legacyMessage(label)), expected, label)
    }
    const receipt = (raw: string, expected: string) => {
      const original = parseLog(raw).parts
      const parts = displayLog(legacyLog(raw), lang)
      assert.equal(parts.map(p => p.text).join(''), expected, raw)
      const links = (items: typeof parts) => items.filter(p => p.kind !== 'text').map(p => p.id ?? p.kind).sort()
      assert.deepEqual(links(parts), links(original), raw)
      assert.equal(lang.translate(legacyLog(raw).message), expected, raw)
    }
    for (const type of iceKinds) {
      assert.ok(pack[type], type)
      const already = t('{0} · already present', { 0: t(type) })
      liveAndReplay({ kind: 'iceType', type, present: true }, already)
      liveAndReplay({ kind: 'iceType', type, present: false }, t(type))
      const gain = t('{card} gains {types} this encounter', { card: title({ id: 'tithe' }), types: t(type) })
      receipt(gainedTypes('Tithe', [type], true) + ' · Pelangi · 1 virus counter',
        [gain, title({ id: 'pelangi' }), t('{n} virus counter', { n: 1 })].join(' · '))
      const question = 'Which subtype should Tithe gain for this encounter?'
      assert.equal(lang.translate(legacyLog(question + ' · ' + type + ' · already present').message), caption(question) + ' · ' + already)
      const effect = 'This ice gains ' + type + ' for this encounter.'
      assert.equal(caption(effect), t('This ice gains {0} for this encounter.', { 0: t(type) }))
    }
    for (const types of lycianSets) {
      const words = types.map(type => t(type))
      liveAndReplay({ kind: 'iceTypes', types }, words.join(' + '))
      const prompt = 'Choose ice subtypes · ' + types.join(' + ')
      assert.equal(caption(prompt), t('Choose ice subtypes') + ' · ' + words.join(' + '))
      assert.equal(lang.translate(legacyMessage(prompt)), caption(prompt))
      receipt(gainedTypes('Lycian Multi-Munition', types, false),
        t('{card} gains {types}', { card: title({ id: 'lycian_multi_munition' }), types: words.join(', ') }))
    }
    for (const type of trashTypes) {
      liveAndReplay({ kind: 'noTarget', type }, t('Trash 1 installed {0} · No target', { 0: t(type) }))
    }
    for (const change of stealthChanges) {
      const sign = (change < 0 ? '−' : '+') + Math.abs(change)
      const expected = t('Spend {credits} for {change} strength', { credits: t('{n} stealth credit', { n: 1 }), change: sign })
      liveAndReplay({ kind: 'stealth', change }, expected)
      receipt('Spend 1 stealth credit for ' + sign + ' strength', expected)
    }
    for (const type of pumpCounters) {
      const expected = t('Spend {credits} for {change} strength', { credits: t('{n} ' + type + ' counter', { n: 1 }), change: '+2' })
      liveAndReplay({ kind: 'counterPump', type }, expected)
      receipt('Spend 1 ' + type + ' counter for +2 strength', expected)
    }
    // Mu Safecracker charges 1 stealth credit for HQ and 2 for R&D.
    for (const cost of ['1 stealth credit', '2 stealth credits']) {
      const raw = 'Pay ' + cost + ' for an extra access?'
      const expected = t('Pay {0} for an extra access?', { 0: t(cost) })
      assert.equal(caption(raw), expected)
      assert.equal(lang.translate(legacyMessage(raw)), expected)
    }
    for (const cost of prices) {
      const credits = t(cost === 1 ? '{n} stealth credit' : '{n} stealth credits', { n: cost })
      const expected = t('Trash with {card}', { card: title({ id: 'lampades' }) }) + ' · ' +
        t('{counter} and {credits}', { counter: t('{n} power counter', { n: 1 }), credits })
      liveAndReplay({ kind: 'lampades', compact: false, cost }, expected)
      liveAndReplay({ kind: 'lampades', compact: true, cost }, t('Trash · 1 power + {0}₡ stealth', { 0: cost }))
      receipt('Trash with Lampades · 1 power counter and ' + cost + (cost === 1 ? ' stealth credit' : ' stealth credits'), expected)
    }
    for (const position of ['top', 'bottom']) {
      const hint = '{0} is on the ' + position + ' of R&D.'
      assert.equal(caption(hint.replace('{0}', 'Tithe')), t(hint, { 0: title({ id: 'tithe' }) }))
    }
    for (const c of corp) {
      const card = c.title
      liveAndReplay({ kind: 'placement', bottom: false, card }, t('Top · above {0}', { 0: title(c) }))
      liveAndReplay({ kind: 'placement', bottom: true, card }, t('Bottom · below {0}', { 0: title(c) }))
    }
    for (let mask = 1; mask < 1 << breakerPairs.length; mask++) {
      const roles = breakerPairs.filter((_, bit) => mask & (1 << bit))
      const lost = roles.map(r => ({ type: r.type, ice: r.plural }))
      const required = roles.map(r => r.breaker)
      assert.equal(breakerAdvice(lost, lang), roles.length === 1
        ? t('Keep a {0} for {1}. None left to draw.', { 0: t(roles[0].type), 1: t(roles[0].plural) })
        : t('No more {0} to draw.', { 0: lang.list(roles.map(r => t(r.type + 's')), 'disjunction') }))
      const names = required.map(id => title({ id }))
      assert.equal(lessonAdvice(required, required, lang), names.length === 1
        ? t('Keep one {card}. Unmark a copy.', { card: names[0] })
        : t('Keep one copy of each of these cards: {cards}.', { cards: lang.list(names) }))
    }
  })
}

test('a live choice localizes only its template and explicitly marked cards, even after serialization', () => {
  const key = 'Choose {0} for {1}'
  const literal = 'Draw · $& {0}'
  const move = labeled(msg(key, cardName('Tithe'), literal))
  const languagePack = language('zh-Hant', {
    [key]: '為{1}選擇{0}',
    [move.label]: 'Wrong lookup',
    [literal]: 'Wrong substitution',
  })
  const recorded = JSON.parse(JSON.stringify(move))
  assert.equal(languagePack.label(recorded), '為' + literal + '選擇' + languagePack.title({ id: 'tithe' }))
  assert.equal(english(recorded.labelMessage), move.label)
  // An interrupted catalog update must not discard or duplicate a cost.
  const damaged = language('zh-Hant', { [key]: '選擇{0}或{0}' })
  assert.equal(damaged.label(move), 'Choose ' + damaged.title({ id: 'tithe' }) + ' for ' + literal)
})
