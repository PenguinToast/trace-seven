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
