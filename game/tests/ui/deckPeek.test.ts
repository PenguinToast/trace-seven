import assert from 'node:assert/strict'
import test from 'node:test'
import { compactView, restoreView } from '../../engine/recordedMessages.ts'
import { boardEvents } from '../../logEvents.ts'
import { deckPeek } from '../../ui/table/deckPeek.ts'
import { add, exercise, fixture, pass, start, step } from '../rulings/corpRulingsHelpers.ts'

test('a private look at the other deck preserves duplicate positions only in the looking seat', () => {
  const g = fixture(true)
  g.active = 'runner'
  const ids = ['hedge_fund', 'hedge_fund', 'offworld_office']
  for (const id of [...ids].reverse()) add(g, id, 'deck')
  const before = g.frame()
  exercise(g.operation(add(g, 'chrysopoeian_skimming'), 0), pass)
  const after = g.frame()
  for (const v of [after.runner, restoreView(JSON.parse(JSON.stringify(compactView(after.runner))))]) {
    const events = boardEvents(before.runner, v)
    assert.deepEqual(deckPeek(events, v)?.ids, ids)
    assert.equal(deckPeek(events, after.corp), undefined)
    assert.equal(deckPeek(events, v, 'public'), undefined)
    assert.equal(deckPeek(events, v, 'omni'), undefined)
    assert.equal(deckPeek([...events, { kind: 'shuffle', side: 'corp', at: 90 }], v), undefined)
    assert.deepEqual(deckPeek([...events, { kind: 'shuffle', side: 'runner', at: 90 }], v)?.ids, ids)
  }
})

test('a Stack picker already shows the looked-at cards', () => {
  const g = fixture()
  const event = add(g, 'blueberry_diesel')
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  while (g.project('corp').decision === 'corp') step(g, 'select')
  const before = g.project('runner')
  step(g, 'play', event)
  const view = g.project('runner')
  const events = boardEvents(before, view)
  assert.ok(events.some(e => e.kind === 'look' && e.ids.length === 2))
  assert.equal(deckPeek(events, view), undefined)
})
