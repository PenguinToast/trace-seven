import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { cardName, msg } from '../../engine/messages.ts'
import { language } from '../../ui/i18n/translator.ts'
import french from '../../data/languages/fr.json' with { type: 'json' }
import german from '../../data/languages/de.json' with { type: 'json' }
import { boardReferences } from '../../ui/table/boardReferences.ts'

const samples = examples('boardReferences')

test('naming an ice in a lesson cannot locate a facedown copy the Runner cannot see', () => {
  const ice = { uid: '86UT8AlWwvFZes', id: 'whitespace' }
  // Even a scripted target or knowledge of the old discard cannot reveal it.
  assert.equal(boardReferences(samples.view('naming-ice-lesson-cannot-locate/runner'), ice.uid).find('Whitespace'), undefined)
  assert.equal(boardReferences(samples.view('naming-ice-lesson-cannot-locate/corp'), ice.uid).find('Whitespace')?.copies[0].uid, ice.uid)
  assert.equal(boardReferences(samples.view('naming-ice-lesson-cannot-locate/runner2')).find('Whitespace')?.copies[0].uid, ice.uid)
})

test('a reference distinguishes the encountered and selected copies from other visible copies', () => {
  const a = { uid: '86UT8AlWwvFZes', id: 'whitespace', server: 'rd' }
  const b = { uid: '-zgnpsCwyWYB3F', id: 'whitespace', server: 'hq' }
  const copies = (index: number, selected?: string) => boardReferences(samples.view('reference-distinguishes-the-encountered-and/copies', index), selected)
    .find('Whitespace')!.copies.map(f => f.uid)
  assert.deepEqual(new Set(copies(0)), new Set([a.uid, b.uid]))
  assert.deepEqual(copies(1), [a.uid])
  assert.deepEqual(copies(2, b.uid), [b.uid])
})

test('a lesson links full names and server numbers only where the seat can see them', () => {
  const agenda = { uid: '86UT8AlWwvFZes', id: 'tomorrows_headline', server: 'remote1' }
  const prose = 'The Catalyst: Convention Breaker runs Server 1, not Server 10. Access Tomorrow’s Headline.'
  const mentions = (side: 'corp' | 'runner') => {
    const parts = boardReferences(samples.view('lesson-links-full-names-and/parts', Number(side === 'corp'))).split(prose)
    assert.equal(parts.map(p => p.text).join(''), prose)
    return parts.flatMap(({ text, ref }) => ref ? [[text, ref.server ?? ref.copies[0].uid]] : [])
  }
  const identity = samples.view('lesson-links-full-names-and/parts').runner.identity
  const publicNames = [
    ['The Catalyst: Convention Breaker', identity.uid],
    ['Server 1', 'remote1'],
  ]
  assert.deepEqual(mentions('runner'), publicNames)
  assert.deepEqual(mentions('corp'), [...publicNames, ['Tomorrow’s Headline', agenda.uid]])
  const lang = language('fr', french)
  const fr = boardReferences(samples.view('lesson-links-full-names-and/fr'), undefined, false, lang)
  assert.equal(fr.find(lang.title(identity))?.copies[0].uid, identity.uid)
  assert(!fr.find(lang.title(agenda))?.copies.some(c => c.uid === agenda.uid))
  const localized = fr.split('Serveur 1 ou serveur 10 ? Piratez le serveur 1.')
  assert.deepEqual(localized.flatMap(p => p.ref ? [p.text] : []), ['Serveur 1', 'serveur 1'])
  assert.equal(fr.find('serveur 1'), fr.find('Server 1'))
})

test('Inflected central names target the same server before a language pack arrives', () => {
  const view = samples.view('inflected-central-names-target-the/view')
  const refs = boardReferences(view, undefined, false, language('ru'))
  const links = refs.split('Из Архивов в HQ.').flatMap(p => p.ref ? [[p.text, p.ref.server]] : [])
  assert.deepEqual(links, [['Архивов', 'archives'], ['HQ', 'hq']])
  assert.equal(refs.find('Архивы'), refs.find('Archives'))
})

test('localized instructions can touch a board name without matching inside other words or server numbers', () => {
  const text = '攻击HQ。Whitespaceを確認。Server 1을 선택。 éHQ HQé 先Server 10へ'
  const hits = (index: number) => {
    const parts = boardReferences(samples.view('localized-instructions-can-touch-board/parts', index)).split(text)
    assert.equal(parts.map(p => p.text).join(''), text)
    return parts.filter(p => p.ref).map(p => p.text)
  }
  assert.deepEqual(hits(0), ['HQ', 'Server 1'])
  assert.deepEqual(hits(1), ['HQ', 'Whitespace', 'Server 1'])
  assert.deepEqual(hits(2), hits(3))
})

test('identical printed names preserve structured links without guessing in prose or exposing hidden cards', () => {
  const image = { uid: 'sUaCutnJ_P4ii2', id: 'complete_image' }
  const picture = { uid: '86UT8AlWwvFZes', id: 'bigger_picture' }
  const de = language('de', german)
  const refs = boardReferences(samples.view('identical-printed-names-preserve-structured/refs'), image.uid, false, de)
  const other = boardReferences(samples.view('identical-printed-names-preserve-structured/other'), undefined, false, de)
  for (const p of [image, picture]) {
    const action = msg('Play {0}', cardName(cards[p.id]))
    const [part] = de.parts(action)
    assert.equal(part.text, 'Gesamtbild (' + cards[p.id].title + ')')
    assert.equal(refs.resolve(part)?.copies[0].uid, p.uid)
    assert.equal(other.resolve(part), undefined)
    assert.equal(refs.split(de.translate(action)).find(p => p.ref)?.ref?.copies[0].uid, p.uid)
  }
  assert.equal(refs.split('Gesamtbild').some(p => p.ref), false)
  for (const part of de.parts(msg('Play {0}', cards[image.id].title)))
    assert.equal(refs.resolve(part), undefined)
})
