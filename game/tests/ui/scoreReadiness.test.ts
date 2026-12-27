import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { ScoreReadiness } from '../../ui/table/agendaFeedback.ts'

const samples = examples('scoreReadiness')

test('Last click lights only the newly scorable copy and only for the Corp', () => {
  const second = { uid: '-zgnpsCwyWYB3F', id: 'offworld_office', server: 'remote2' }
  const ready = new ScoreReadiness()
  assert.deepEqual(ready.update(samples.view('last-click-lights-only-the/corp'), true), [])
  const v = samples.view('last-click-lights-only-the/corp2')
  assert.equal(v.corp.clicks, 0)
  assert.deepEqual(ready.update(v, false), [second.uid])
  assert.deepEqual(ready.update(samples.view('last-click-lights-only-the/runner'), false), [])
  assert.deepEqual(ready.update(v, false, 'public'), [])
})

test('A requirement drop lights the first legal Score, even after a closed window', () => {
  const card = { uid: '86UT8AlWwvFZes', id: 'offworld_office', server: 'remote1' }
  const ready = new ScoreReadiness()
  const before = samples.view('requirement-drop-lights-the-first/before')
  assert.deepEqual(ready.update(before, true), [])
  const v = samples.view('requirement-drop-lights-the-first/corp')
  const waiting = { ...v, actions: [], nextActions: v.actions }
  assert.deepEqual(ready.update(waiting, false), [])
  assert.deepEqual(ready.update(v, false), [card.uid])
  assert.deepEqual(ready.update(waiting, false), [])
  assert.deepEqual(ready.update(v, false), [])
  // Losing the discount rearms this copy. Seeking past the rez is silent.
  assert.deepEqual(ready.update(before, false), [])
  assert.deepEqual(ready.update(v, false), [card.uid])
  assert.deepEqual(ready.update(v, true), [])
})
