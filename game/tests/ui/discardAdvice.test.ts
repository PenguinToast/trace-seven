import test from 'node:test'
import assert from 'node:assert/strict'
import { missingKeeps } from '../../story/keep.ts'
import { discardAdvice } from '../../ui/table/discardAdvice.ts'
import { fixture, install } from '../rulings/corpRulingsHelpers.ts'

test('Either physical copy satisfies a lesson goal. The discard must preserve each required title.', () => {
  const hand = [{ uid: 'a', id: 'carmen' }, { uid: 'b', id: 'carmen' }, { uid: 'c', id: 'unity' }]
  const keep = ['carmen', 'unity']
  assert.deepEqual(missingKeeps(hand, ['a'], keep), [])
  assert.deepEqual(missingKeeps(hand, ['b'], keep), [])
  assert.deepEqual(missingKeeps(hand, ['a', 'b'], keep), ['carmen'])
  assert.deepEqual(missingKeeps(hand, ['a', 'c'], keep), ['unity'])
})

test('Discard coaching tracks the last fracter across the grip, stack, heap and rig', () => {
  const g = fixture()
  const [a, b] = [...g.runner.hand, ...g.runner.deck].filter(p => p.id === 'cleaver')
  for (const p of [a, b]) if (p.zone !== 'hand') g.move(p, 'hand')
  const warned = (...marked: string[]) => {
    const v = g.project('runner')
    return !!discardAdvice(v, v.decklist, new Set(v.runner.hand.map(f => f.uid)), 2, marked)?.warning
  }
  assert.ok(!warned(a.uid))
  assert.ok(warned(a.uid, b.uid))
  g.move(b, 'deck')
  assert.ok(!warned(a.uid))
  g.move(b, 'discard')
  assert.ok(warned(a.uid))

  const v = g.project('runner')
  const options = new Set(v.runner.hand.map(f => f.uid))
  assert.equal(discardAdvice(v, undefined, options, 1, [a.uid]), undefined)
  assert.equal(discardAdvice(v, { ...v.decklist, cleaver: 1 }, options, 1, [a.uid]), undefined)
  assert.equal(discardAdvice(g.project('corp'), v.decklist, options, 1, [a.uid]), undefined)

  install(g, 'gauss')
  assert.ok(!warned(a.uid))
})
