import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { translated } from '../../ui/i18n/messages.ts'
import { language } from '../../ui/i18n/translator.ts'
import { feedbackLabel, resourceLabel } from '../../ui/table/feedbackText.ts'

test('Encounter captions reuse printed subroutines and keep source cards outside compound effects', () => {
  for (const locale of translated) {
    const catalog = JSON.parse(readFileSync(new URL('../../data/languages/' + locale + '.json', import.meta.url), 'utf8'))
    const lang = language(locale, catalog)
    const rule = 'Give the Runner 1 tag. Trash this ice.'
    const printed = lang.t('[subroutine] ' + rule).replace(/^\[subroutine\]\s*/, '')
    assert.notEqual(printed, rule, locale)
    assert.equal(lang.caption('↳ ' + rule), '↳ ' + printed, locale)
    const effect = 'Ice −1 strength · spend a virus'
    assert.equal(lang.caption('Leech · ' + effect, 'leech'), lang.card(cards.leech).title + ' · ' + lang.t(effect), locale)
  }
})

test('Optional run consequences and receipts keep their prices, copy numbers and payment source', () => {
  const catalog = JSON.parse(readFileSync(new URL('../../data/languages/zh-Hant.json', import.meta.url), 'utf8'))
  const lang = language('zh-Hant', catalog)
  const question = 'Run Archives again for free?'
  const warning = 'Bypass Kessleroid if you encounter it again.'
  assert.doesNotMatch(lang.t(question), /[a-zA-Z]|\{\d+\}/)
  assert.equal(lang.t(question + ' ' + warning), lang.t(question) + ' ' + lang.t(warning))
  const payment = resourceLabel({
    side: 'runner', kind: 'storedCredits', source: 'Install', reason: 'paid', amount: -2, bank: 'Sure Gamble #2',
  }, false, lang)
  assert.ok(payment.includes('−2₡'))
  assert.ok(payment.includes(lang.card(cards.sure_gamble).title + ' #2'))
  const formula = '1 base + 3 from power spent − 2 prevented'
  assert.equal(feedbackLabel(formula, language('en')), formula)
  assert.deepEqual(feedbackLabel(formula, lang).match(/\d+|[+−]/g), ['1', '+', '3', '−', '2'])
  assert.doesNotMatch(feedbackLabel(formula, lang), /[a-zA-Z]/)
})
