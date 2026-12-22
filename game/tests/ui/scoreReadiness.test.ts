import assert from 'node:assert/strict'
import test from 'node:test'
import { ScoreReadiness } from '../../ui/table/agendaFeedback.ts'
import { agenda, fixture, install, start, step } from '../rulings/corpRulingsHelpers.ts'

test('Last click lights only the newly scorable copy and only for the Corp', () => {
  const g = fixture()
  agenda(g, 'offworld_office')
  const second = agenda(g, 'offworld_office')
  second.counters.advancement--
  start(g)
  step(g, 'credit')
  step(g, 'credit')
  const ready = new ScoreReadiness()
  assert.deepEqual(ready.update(g.project('corp'), true), [])
  step(g, 'advance', second)
  const v = g.project('corp')
  assert.equal(v.corp.clicks, 0)
  assert.deepEqual(ready.update(v, false), [second.uid])
  assert.deepEqual(ready.update(g.project('runner'), false), [])
  assert.deepEqual(ready.update(v, false, 'public'), [])
})

test('A requirement drop lights the first legal Score, even after a closed window', () => {
  const g = fixture()
  const card = agenda(g, 'offworld_office')
  card.counters.advancement--
  const grid = install(g, 'sansan_city_grid', card.server)
  g.corp.credits = 8
  start(g)
  const ready = new ScoreReadiness()
  const before = g.project('corp')
  assert.deepEqual(ready.update(before, true), [])
  step(g, 'rez', grid)
  const v = g.project('corp')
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
