import assert from 'node:assert/strict'
import test from 'node:test'
import { compactView, restoreView } from '../../engine/recordedMessages.ts'
import { positionBudget, view as validView } from '../../engine/replayBoard.ts'
import { boardEvents } from '../../logEvents.ts'
import { deckPeek } from '../../ui/table/deckPeek.ts'
import { add, exercise, fixture, install, pass, start, step } from '../rulings/corpRulingsHelpers.ts'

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
    const look = deckPeek(events, v)
    assert.ok(look?.kind === 'look')
    assert.deepEqual(look.ids, ids)
    assert.equal(deckPeek(events, after.corp), undefined)
    assert.equal(deckPeek(events, v, 'public'), undefined)
    assert.equal(deckPeek(events, v, 'omni'), undefined)
    assert.equal(deckPeek([...events, { kind: 'shuffle', side: 'corp', at: 90 }], v), undefined)
    assert.equal(deckPeek([...events, { kind: 'shuffle', side: 'runner', at: 90 }], v), look)
  }
  for (const v of [after.corp, restoreView(JSON.parse(JSON.stringify(compactView(after.corp))))]) {
    const events = boardEvents(before.corp, v)
    const peek = deckPeek(events, v)
    assert.ok(peek?.kind === 'peek' && peek.count === 3)
    assert.deepEqual(Object.keys(peek).sort(), ['at', 'cause', 'count', 'deck', 'kind', 'offset', 'side'])
    assert.equal(deckPeek(events, after.runner), undefined)
    assert.equal(deckPeek(events, v, 'omni'), undefined)
    assert.equal(deckPeek(events, v, 'public'), undefined)
    assert.ok(validView(v, positionBudget()))
    const extra = { ...peek, ids }
    assert.ok(validView({ ...v, events: v.events!.map(e => e === peek ? extra : e) }, positionBudget()))
    assert.ok(!('ids' in extra))
  }
})

test('a public Q-Loop trigger keeps both possible answers indistinguishable to the Corp', () => {
  const answer = (yes: boolean) => {
    const g = fixture(true)
    g.active = 'runner'
    install(g, 'prognostic_q_loop')
    start(g)
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
    const before = g.frame()
    g.apply('runner', before.runner.actions.find(a => a.answer === yes)!.key)
    const after = g.frame()
    assert.equal(boardEvents(before.runner, after.runner).some(e => e.kind === 'look'), yes)
    const events = boardEvents(before.corp, after.corp)
    assert.equal(deckPeek(events, after.corp), undefined)
    return events
  }
  assert.deepEqual(answer(true), answer(false))
})

test('a Stack picker already shows the looked-at cards', () => {
  const g = fixture()
  const event = add(g, 'blueberry_diesel')
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  while (g.project('corp').decision === 'corp') step(g, 'select')
  const before = g.project('runner')
  const prior = g.project('corp')
  step(g, 'play', event)
  const view = g.project('runner')
  const events = boardEvents(before, view)
  assert.ok(events.some(e => e.kind === 'look' && e.ids.length === 2))
  assert.equal(deckPeek(events, view), undefined)
  const corp = g.project('corp')
  const fan = deckPeek(boardEvents(prior, corp), corp)
  assert.ok(fan?.kind === 'peek' && fan.deck === 'runner' && fan.count === 2)
})
