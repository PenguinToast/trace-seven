import { examples } from './examples.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { missingKeeps } from '../../story/keep.ts'
import { discardAdvice } from '../../ui/table/discardAdvice.ts'

const samples = examples('discardAdvice')

test('Either physical copy satisfies a lesson goal. The discard must preserve each required title.', () => {
  const hand = [{ uid: 'a', id: 'carmen' }, { uid: 'b', id: 'carmen' }, { uid: 'c', id: 'unity' }]
  const keep = ['carmen', 'unity']
  assert.deepEqual(missingKeeps(hand, ['a'], keep), [])
  assert.deepEqual(missingKeeps(hand, ['b'], keep), [])
  assert.deepEqual(missingKeeps(hand, ['a', 'b'], keep), ['carmen'])
  assert.deepEqual(missingKeeps(hand, ['a', 'c'], keep), ['unity'])
})

test('Discard coaching tracks the last fracter across the grip, stack, heap and rig', () => {
  const grip = samples.view('discard-coaching-tracks-the-last/runner', 0).runner.hand
  const [a, b] = grip.filter(f => f.id === 'cleaver')
  const warned = (index: number, ...marked: string[]) => {
    const v = samples.view('discard-coaching-tracks-the-last/runner', index)
    return !!discardAdvice(v, v.decklist, new Set(v.runner.hand.map(f => f.uid)), 2, marked)?.warning
  }
  assert.ok(!warned(0, a.uid))
  assert.ok(warned(1, a.uid, b.uid))
  assert.ok(!warned(2, a.uid))
  assert.ok(warned(3, a.uid))
  const v = samples.view('discard-coaching-tracks-the-last/runner2')
  const options = new Set(v.runner.hand.map(f => f.uid))
  assert.equal(discardAdvice(v, undefined, options, 1, [a.uid]), undefined)
  assert.equal(discardAdvice(v, { ...v.decklist, cleaver: 1 }, options, 1, [a.uid]), undefined)
  assert.equal(discardAdvice(samples.view('discard-coaching-tracks-the-last/corp'), v.decklist, options, 1, [a.uid]), undefined)
  assert.ok(!warned(4, a.uid))
})
