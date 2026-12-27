import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { compactView, restoreView } from '../../engine/recordedMessages.ts'
import { positionBudget, view as validView } from '../../engine/replayBoard.ts'
import { boardEvents } from '../../logEvents.ts'
import { deckPeek } from '../../ui/table/deckPeek.ts'

const samples = examples('deckPeek')

test('a private look at the other deck preserves duplicate positions only in the looking seat', () => {
  const ids = ['hedge_fund', 'hedge_fund', 'offworld_office']
  const before = samples.frame('private-look-the-other-deck/before')
  const after = samples.frame('private-look-the-other-deck/after')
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
    const before = samples.frame('public-loop-trigger-keeps-both/before')
    const after = samples.frame('public-loop-trigger-keeps-both/after', yes ? 0 : 1)
    assert.equal(boardEvents(before.runner, after.runner).some(e => e.kind === 'look'), yes)
    const events = boardEvents(before.corp, after.corp)
    assert.equal(deckPeek(events, after.corp), undefined)
    return events
  }
  assert.deepEqual(answer(true), answer(false))
})

test('a Stack picker already shows the looked-at cards', () => {
  const before = samples.view('stack-picker-already-shows-the/before')
  const prior = samples.view('stack-picker-already-shows-the/prior')
  const view = samples.view('stack-picker-already-shows-the/view')
  const events = boardEvents(before, view)
  assert.ok(events.some(e => e.kind === 'look' && e.ids.length === 2))
  assert.equal(deckPeek(events, view), undefined)
  const corp = samples.view('stack-picker-already-shows-the/corp')
  const fan = deckPeek(boardEvents(prior, corp), corp)
  assert.ok(fan?.kind === 'peek' && fan.deck === 'runner' && fan.count === 2)
})
