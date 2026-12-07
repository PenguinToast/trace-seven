import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { translated } from '../../ui/i18n/messages.ts'
import { language } from '../../ui/i18n/translator.ts'
import { definitionText, findTerms, glossaryEntry, glossaryTerms, lessonTerms } from '../../ui/table/lessonTerms.ts'

function pack(locale: typeof translated[number]) {
  const catalog = JSON.parse(readFileSync(new URL('../../data/languages/' + locale + '.json', import.meta.url), 'utf8'))
  return language(locale, catalog)
}

test('Every translated term retains its own definition and is searchable even when labels coincide', () => {
  for (const locale of translated) {
    const lang = pack(locale)
    for (const term of glossaryTerms) {
      const label = lang.t(term.label)
      const message = locale + ' ' + term.label
      assert.ok(findTerms(label, lang).includes(term), message)
      assert.equal(lessonTerms(label, undefined, lang, term.label).find(part => part.term)?.term, term, message)
    }
  }
})

test('A translated card or role must not acquire a link for a keyword inside its name', () => {
  for (const locale of translated) {
    const lang = pack(locale)
    for (const card of Object.values(cards)) {
      for (const { title } of [card, ...card.faces]) {
        const name = lang.name(title)!
        assert.ok(!lessonTerms(name, undefined, lang, title).some(part => part.term), locale + ' ' + name)
      }
    }
    const role = lang.t('Runner')
    assert.ok(!lessonTerms(role, undefined, lang, 'The Runner can make a run.').some(part => part.term), locale)
  }
})

test('Definitions follow the intended concept in context and localize card references', () => {
  const de = pack('de')
  const source = 'Install Whitespace on HQ for 1 click. Pay 2 credits during a run to rez the ice and turn it on.'
  const terms = lessonTerms(de.names(de.t(source)), undefined, de, source)
  assert.equal(terms.find(part => part.text === 'laden')?.term, glossaryEntry('Rez'))
  assert.ok(!lessonTerms('laden', undefined, de).some(part => part.term))
  const zh = pack('zh-Hant')
  const declined = lessonTerms('即使你放棄了首次觸發的效果也一樣', undefined, zh, 'even if you declined a first-time effect')
  assert.ok(!declined.some(part => part.term === glossaryEntry('Forfeit')))
  assert.ok(definitionText(glossaryEntry('Fracter')!, zh).includes(zh.card(cards.cleaver).title))
})
