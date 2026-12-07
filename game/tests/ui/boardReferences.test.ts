import assert from 'node:assert/strict'
import test from 'node:test'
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
