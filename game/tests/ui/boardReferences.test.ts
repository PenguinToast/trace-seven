import assert from 'node:assert/strict'
import test from 'node:test'
import { cardName, english, msg } from '../../engine/messages.ts'
import { language } from '../../ui/i18n/translator.ts'
import german from '../../data/languages/de.json' with { type: 'json' }
import { boardReferences } from '../../ui/table/boardReferences.ts'
import { activate, add, exercise, fixture, install, run } from '../rulings/corpRulingsHelpers.ts'

test('naming an ice in a lesson cannot locate a facedown copy the Runner cannot see', () => {
  const g = fixture()
  const ice = add(g, 'whitespace', 'discard')
  ice.faceup = true
  exercise(g.install(ice, 'hq', Infinity))
  // Even a scripted target or knowledge of the old discard cannot reveal it.
  assert.equal(boardReferences(g.project('runner'), ice.uid).find('Whitespace'), undefined)
  assert.equal(boardReferences(g.project('corp'), ice.uid).find('Whitespace')?.copies[0].uid, ice.uid)
  activate(g, ice)
  assert.equal(boardReferences(g.project('runner')).find('Whitespace')?.copies[0].uid, ice.uid)
})

test('a reference distinguishes the encountered and selected copies from other visible copies', () => {
  const g = fixture()
  const a = install(g, 'whitespace', 'rd')
  const b = install(g, 'whitespace', 'hq')
  activate(g, a)
  activate(g, b)
  const copies = (selected?: string) => boardReferences(g.project('runner'), selected)
    .find('Whitespace')!.copies.map(f => f.uid)
  assert.deepEqual(new Set(copies()), new Set([a.uid, b.uid]))
  run(g).ice = a
  assert.deepEqual(copies(), [a.uid])
  assert.deepEqual(copies(b.uid), [b.uid])
})

test('a lesson links full names and server numbers only where the seat can see them', () => {
  const g = fixture()
  const agenda = install(g, 'tomorrows_headline', 'new')
  const prose = 'The Catalyst: Convention Breaker runs Server 1, not Server 10. Access Tomorrow’s Headline.'
  const mentions = (side: 'corp' | 'runner') => {
    const parts = boardReferences(g.project(side)).split(prose)
    assert.equal(parts.map(p => p.text).join(''), prose)
    return parts.flatMap(({ text, ref }) => ref ? [[text, ref.server ?? ref.copies[0].uid]] : [])
  }
  const publicNames = [
    ['The Catalyst: Convention Breaker', g.runner.identity.uid],
    ['Server 1', g.servers.at(-1)!.id],
  ]
  assert.deepEqual(mentions('runner'), publicNames)
  assert.deepEqual(mentions('corp'), [...publicNames, ['Tomorrow’s Headline', agenda.uid]])
  const fr = boardReferences(g.project('runner'), undefined, false, {
    locale: 'fr',
    translate: m => english(m).replace('Server', 'Serveur'),
    title: f => f.id === g.runner.identity.id ? 'Le Catalyseur' : 'Carte cachée',
  })
  assert.equal(fr.find('Le Catalyseur')?.copies[0].uid, g.runner.identity.uid)
  assert(!fr.find('Carte cachée')?.copies.some(c => c.uid === agenda.uid))
  const localized = fr.split('Serveur 1 ou serveur 10 ? Piratez le serveur 1.')
  assert.deepEqual(localized.flatMap(p => p.ref ? [p.text] : []), ['Serveur 1', 'serveur 1'])
  assert.equal(fr.find('serveur 1'), fr.find('Server 1'))
})

test('Inflected central names target the same server before a language pack arrives', () => {
  const view = fixture().project('runner')
  const refs = boardReferences(view, undefined, false, language('ru'))
  const links = refs.split('Из Архивов в HQ.').flatMap(p => p.ref ? [[p.text, p.ref.server]] : [])
  assert.deepEqual(links, [['Архивов', 'archives'], ['HQ', 'hq']])
  assert.equal(refs.find('Архивы'), refs.find('Archives'))
})

test('localized instructions can touch a board name without matching inside other words or server numbers', () => {
  const g = fixture()
  const ice = install(g, 'whitespace', 'new')
  const text = '攻击HQ。Whitespaceを確認。Server 1을 선택。 éHQ HQé 先Server 10へ'
  const hits = (side: 'corp' | 'runner') => {
    const parts = boardReferences(g.project(side)).split(text)
    assert.equal(parts.map(p => p.text).join(''), text)
    return parts.filter(p => p.ref).map(p => p.text)
  }
  assert.deepEqual(hits('runner'), ['HQ', 'Server 1'])
  assert.deepEqual(hits('corp'), ['HQ', 'Whitespace', 'Server 1'])
  activate(g, ice)
  assert.deepEqual(hits('runner'), hits('corp'))
})

test('identical printed names preserve structured links without guessing in prose or exposing hidden cards', () => {
  const g = fixture()
  const image = add(g, 'complete_image')
  const picture = add(g, 'bigger_picture')
  const de = language('de', german)
  const refs = boardReferences(g.project('corp'), image.uid, false, de)
  const other = boardReferences(g.project('runner'), undefined, false, de)
  for (const p of [image, picture]) {
    const action = msg('Play {0}', cardName(p.card))
    const [part] = de.parts(action)
    assert.equal(part.text, 'Gesamtbild (' + p.card.title + ')')
    assert.equal(refs.resolve(part)?.copies[0].uid, p.uid)
    assert.equal(other.resolve(part), undefined)
    assert.equal(refs.split(de.translate(action)).find(p => p.ref)?.ref?.copies[0].uid, p.uid)
  }
  assert.equal(refs.split('Gesamtbild').some(p => p.ref), false)
  for (const part of de.parts(msg('Play {0}', image.card.title)))
    assert.equal(refs.resolve(part), undefined)
})
