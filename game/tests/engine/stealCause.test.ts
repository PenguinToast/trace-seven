import assert from 'node:assert/strict'
import test from 'node:test'
import { captionCause } from '../../engine/recordedLinks.ts'
import { add, fixture, install } from '../rulings/corpRulingsHelpers.ts'
import { next, play } from '../rulings/rigCases.ts'

const viewers = ['runner', 'corp', 'spectator', 'omni'] as const

test('Basic and multiaccess steals point to the right run or play in each viewer’s log', () => {
  const g = fixture(true)
  g.active = 'runner'
  g.corp.hand = []
  const top = add(g, 'offworld_office', 'deck')
  add(g, top.id)
  add(g, top.id)
  const event = add(g, 'jailbreak')
  const held = add(g, event.id)

  play(g.makeRun('rd'), d => {
    if (d.phase === 'access') {
      assert.equal(g.project('runner').accessing?.id, top.id)
      for (const viewer of ['corp', 'spectator'] as const) {
        const v = g.project(viewer)
        assert.equal(v.accessing, undefined)
        assert.ok(!JSON.stringify(v).includes(top.uid))
      }
    }
    return next(d)
  })
  // The private R&D access shifts the later play and win in the Runner's log.
  assert.notEqual(g.project('runner').logCount, g.project('spectator').logCount)
  assert.throws(() => play(g.play(event)), () => g.winner === 'runner')

  for (const viewer of viewers) {
    const v = g.project(viewer)
    const basic = v.events!.find(e => e.kind === 'run' && e.start?.server === 'rd')!
    const played = v.events!.find(e => e.kind === 'play' && e.uid === event.uid)!
    const steals = v.events!.filter(e => e.kind === 'steal')
    const jailbreak = { kind: 'card', id: event.id, uid: event.uid, playAt: played.at }
    assert.deepEqual(steals.map(e => captionCause(v, e.at)), [
      { kind: 'entry', at: basic.at }, jailbreak, jailbreak,
    ])
    assert.equal(v.agendaWin?.at, steals[2].at)
    if (viewer === 'corp' || viewer === 'spectator') assert.ok(!JSON.stringify(v).includes(held.uid))
  }
})

test('Virtuoso owns its follow-up breach between two plays of the same Khusyuk', () => {
  const g = fixture(true)
  g.active = 'runner'
  g.corp.hand = []
  g.runner.credits = 10
  const virtuoso = install(g, 'virtuoso')
  g.flags['mark:rd'] = 1
  const event = add(g, 'khusyuk')
  add(g, 'offworld_office', 'deck')
  add(g, 'offworld_office')

  play(g.play(event))
  assert.equal(event.zone, 'discard')
  add(g, 'offworld_office', 'deck')
  assert.throws(() => play(g.play(event)), () => g.winner === 'runner')

  for (const viewer of viewers) {
    const v = g.project(viewer)
    const plays = v.events!.filter(e => e.kind === 'play' && e.uid === event.uid)
    assert.equal(plays.length, 2)
    const steals = v.events!.filter(e => e.kind === 'steal')
    assert.deepEqual(steals.map(e => captionCause(v, e.at)), [
      { kind: 'card', id: event.id, uid: event.uid, playAt: plays[0].at },
      { kind: 'card', id: virtuoso.id, uid: virtuoso.uid },
      { kind: 'card', id: event.id, uid: event.uid, playAt: plays[1].at },
    ])
    assert.equal(v.agendaWin?.at, steals[2].at)
  }
})
