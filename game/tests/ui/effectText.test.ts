import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { translated } from '../../ui/i18n/messages.ts'
import { language } from '../../ui/i18n/translator.ts'
import { cardAlias, english, joinMessages, msg } from '../../engine/messages.ts'
import { damageCalculationMessage } from '../../ui/table/damageCalculation.ts'
import { resourceLabel } from '../../ui/table/feedbackText.ts'

test('Encounter captions reuse printed subroutines and keep source cards outside compound effects', () => {
  for (const locale of translated) {
    const catalog = JSON.parse(readFileSync(new URL('../../data/languages/' + locale + '.json', import.meta.url), 'utf8'))
    const lang = language(locale, catalog)
    const rule = 'Give the Runner 1 tag. Trash this ice.'
    const printed = lang.t('[subroutine] ' + rule).replace(/^\[subroutine\]\s*/, '')
    assert.notEqual(printed, rule, locale)
    assert.equal(lang.translate(msg('↳ {0}', msg(rule))), '↳ ' + printed, locale)
    const effect = 'Ice −1 strength · spend a virus'
    assert.equal(lang.translate(joinMessages([cardAlias('Leech'), msg(effect)])), lang.card(cards.leech).title + ' · ' + lang.t(effect), locale)
  }
})

test('Optional run consequences and receipts keep their prices, copy numbers and payment source', () => {
  const catalog = JSON.parse(readFileSync(new URL('../../data/languages/zh-Hant.json', import.meta.url), 'utf8'))
  const lang = language('zh-Hant', catalog)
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
