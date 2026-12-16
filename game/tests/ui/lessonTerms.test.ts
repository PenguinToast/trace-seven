import assert from 'node:assert/strict'
import { pack } from './languagePack.ts'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { translated } from '../../ui/i18n/messages.ts'
import { language } from '../../ui/i18n/translator.ts'
import { pileName } from '../../ui/table/piles.ts'
import { definitionText, findTerms, glossaryEntry, glossaryTerms, lessonTerms } from '../../ui/table/lessonTerms.ts'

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

test('Printed Runner pile names lead to the correct deck and discard definitions', () => {
  for (const [locale, deck, discard] of [['es', 'Montón', 'Pila'], ['ca', 'Muntó', 'Pila'], ['pt', 'Pilha', 'Lixeira']] as const) {
    const lang = pack(locale)
    for (const [zone, label] of [['deck', deck], ['discard', discard]] as const) {
      const key = pileName('runner', zone)
      assert.equal(lang.t(key), label)
      assert.equal(findTerms(label, lang)[0], glossaryEntry(key))
    }
  }
})

test('Printed inflections and terms next to quantities link to the intended concept', () => {
  for (const [locale, text, label, link] of [
    ['pl', 'w katalogu głównym', 'Root', 'katalogu głównym'],
    ['ru', 'из корня', 'Root', 'корня'],
    ['pl', 'zainstalowanych kart', 'Install', 'zainstalowanych'],
    ['ru', 'сломайте 1 подпрограмму', 'Subroutine', 'подпрограмму'],
    ['ko', '훔쳤다면', 'Steal', '훔쳤다면'],
    ['ko', '2크레딧을', 'Credit', '크레딧'],
    ['ja', '1クリック', 'Click', 'クリック'],
    ['zh-Hant', '1信用點', 'Credit', '信用點'],
    ['zh-Hans', '威胁3', 'Threat', '威胁'],
    ['ja', 'プログラム1枚', 'Program', 'プログラム'],
  ] as const) {
    const lang = pack(locale)
    const linked = lessonTerms(text, undefined, lang, label).filter(p => p.term)
    assert.deepEqual(linked, [{ text: link, term: glossaryEntry(label) }])
    assert.ok(findTerms(link, lang).includes(glossaryEntry(label)!))
    assert.ok(!lessonTerms(text, undefined, lang, 'Draw a card.').some(p => p.term))
  }
  assert.ok(!lessonTerms('AP3 3AP').some(p => p.term))
})

test('A phrase for ending the run still links Run when it describes timing', () => {
  const fr = pack('fr')
  const links = (text: string, source: string) => lessonTerms(text, undefined, fr, source)
    .filter(p => p.term).map(p => [p.text, p.term!.label])
  assert.deepEqual(links('Fin du piratage.', 'End the run.'), [['Fin du piratage', 'End the run']])
  assert.deepEqual(links('À la fin du piratage', 'At the end of the run'), [['piratage', 'Run']])
})

test('Definitions follow the intended concept in context and localize card references', () => {
  // Exercise an ambiguous translation even if the current labels differ.
  const de = language('de', { ...pack('de').catalog, Load: 'Laden' })
  const source = 'Install Whitespace on HQ for 1 click. Pay 2 credits during a run to rez the ice and turn it on.'
  const terms = lessonTerms(de.names(de.t(source)), undefined, de, source)
  assert.equal(terms.find(part => part.text === 'laden')?.term, glossaryEntry('Rez'))
  assert.ok(!lessonTerms('laden', undefined, de).some(part => part.term))
  const zh = pack('zh-Hant')
  const declined = lessonTerms('即使你放棄了首次觸發的效果也一樣', undefined, zh, 'even if you declined a first-time effect')
  assert.ok(!declined.some(part => part.term === glossaryEntry('Forfeit')))
  assert.ok(definitionText(glossaryEntry('Fracter')!, zh).includes(zh.card(cards.cleaver).title))
})
