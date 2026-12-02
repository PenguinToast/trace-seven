import test from 'node:test'
import assert from 'node:assert/strict'
import { boardEvents, eventCaption, newEvents } from '../../logEvents.ts'
import { add, exercise, fixture, live, pass, start, step, use } from '../rulings/corpRulingsHelpers.ts'

test('Petty Cash goes to Archives from HQ and leaves the game when replayed from Archives', () => {
  for (const zone of ['hand', 'discard'] as const) {
    const g = fixture()
    const held = add(g, 'petty_cash')
    const played = add(g, 'petty_cash', zone)
    played.faceup = zone === 'discard'
    start(g)
    const before = g.frame()
    step(g, 'play', played)
    for (const seat of ['corp', 'runner'] as const) {
      const v = g.project(seat)
      const events = boardEvents(before[seat], v)
      assert.equal(v.corp.credits, before[seat].corp.credits + 2)
      assert.equal(v.corp.clicks, before[seat].corp.clicks - (zone === 'hand' ? 1 : 0))
      assert.deepEqual(events.map(e => e.kind), ['play', 'resolve'])
      const [play, end] = events
      assert.ok(play.kind === 'play' && end.kind === 'resolve')
      assert.equal(play.zone, zone)
      assert.equal(play.uid, played.uid)
      assert.equal(end.uid, play.uid)
      assert.equal(end.destination, zone === 'hand' ? 'discard' : 'removed')
      assert.equal(eventCaption(v, end), undefined)
      assert.deepEqual(newEvents(before[seat], v), ['corp plays Petty Cash', 'corp gains 5 credits · Petty Cash'])
      if (zone === 'discard') assert.equal(v.corp.other.at(-1)?.otherZone, 'removed')
      else assert.equal(v.corp.discard.at(-1)?.uid, played.uid)
      if (seat === 'runner') assert.ok(!JSON.stringify(v).includes(held.uid))
    }
  }
})

test('Spin Doctor leaves the game before the Archives choice without trashing or exposing the selected cards', () => {
  const g = fixture()
  const spin = live(g, 'spin_doctor')
  const facedown = add(g, 'bellona', 'discard')
  const before = g.project('runner')
  let removed = false
  use(g, spin, d => {
    const v = g.project('runner')
    const [event] = boardEvents(before, v)
    assert.ok(event.kind === 'remove')
    assert.equal(event.uid, spin.uid)
    assert.equal(event.from, spin.server)
    assert.equal(v.corp.other[0].otherZone, 'removed')
    assert.equal(v.logCount, before.logCount)
    assert.deepEqual(boardEvents(v, g.project('runner')), [])
    removed = true
    return d.options.findIndex(o => o.card === facedown.uid)
  })
  assert.ok(removed)
  const after = g.project('runner')
  assert.ok(!JSON.stringify(after).includes(facedown.id))
  assert.deepEqual(boardEvents(before, after).map(e => e.kind), ['remove', 'shuffle'])
})

test('Deep Dive separates the resolving event from cards temporarily set aside for access', () => {
  const g = fixture()
  const event = add(g, 'deep_dive')
  g.active = 'runner'
  const before = g.project('runner')
  let sawAside = false
  exercise(g.operation(event, 0), d => {
    const v = g.project('runner')
    assert.equal(v.runner.other[0].otherZone, 'resolving')
    if (v.corp.other.length === 8) {
      sawAside = true
      assert.ok(v.corp.other.every(f => f.otherZone === 'aside'))
      assert.ok(boardEvents(before, v).some(e => e.kind === 'aside'))
      assert.ok(!boardEvents(before, v).some(e => e.kind === 'resolve' || e.kind === 'remove'))
    }
    return pass(d)
  })
  assert.ok(sawAside)
  assert.equal(g.corp.other.length, 0)
  const [end] = boardEvents(before, g.project('runner')).filter(e => e.kind === 'resolve')
  assert.equal(end.uid, event.uid)
  assert.equal(end.destination, 'discard')
})

test('SYNC Rerouting stays active for the Runner turn and enters Archives at the start of the next Corp turn', () => {
  const g = fixture()
  const lockdown = add(g, 'sync_rerouting')
  start(g)
  step(g, 'play', lockdown)
  for (const action of ['credit', 'credit', 'end-turn', 'select']) step(g, action)
  for (let i = 0; i < 4; i++) step(g, 'credit')
  const v = g.project('runner')
  assert.equal(v.corp.other[0].otherZone, 'resolving')
  assert.ok(!v.events?.some(e => e.kind === 'resolve'))
  step(g, 'end-turn')
  const [end, draw] = boardEvents(v, g.project('runner'))
  assert.ok(end.kind === 'resolve' && end.uid === lockdown.uid && end.destination === 'discard')
  assert.ok(draw.kind === 'draw' && !draw.uids)
})
