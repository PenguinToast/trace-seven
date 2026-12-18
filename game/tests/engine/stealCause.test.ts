import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { captionCause } from '../../engine/recordedLinks.ts'
import { sample } from '../../puzzles/starters.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { add, fixture, install, step } from '../rulings/corpRulingsHelpers.ts'
import { next, play } from '../rulings/rigCases.ts'
import { reopen } from './restore.ts'

const viewers = ['runner', 'corp', 'spectator', 'omni'] as const

test('Run outcomes, accesses and steals point to the right run or play in each viewer’s log', () => {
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
    const hq = v.events!.find(e => e.kind === 'run' && e.start?.server === 'hq')!
    const played = v.events!.find(e => e.kind === 'play' && e.uid === event.uid)!
    const steals = v.events!.filter(e => e.kind === 'steal')
    const jailbreak = { kind: 'card', id: event.id, uid: event.uid, playAt: played.at }
    const causes = [{ kind: 'entry', at: basic.at }, jailbreak, jailbreak]
    assert.deepEqual(captionCause(v, hq.at), jailbreak)
    const successes = v.events!.filter(e => e.kind === 'successfulRun')
    assert.deepEqual(successes.map(e => captionCause(v, e.at)), [causes[0], { kind: 'entry', at: hq.at }])
    const accesses = v.events!.filter(e => e.kind === 'run' && e.access)
    assert.deepEqual(accesses.map(e => captionCause(v, e.at)), viewer === 'corp' || viewer === 'spectator' ? causes.slice(1) : causes)
    assert.deepEqual(steals.map(e => captionCause(v, e.at)), causes)
    assert.equal(v.agendaWin?.at, steals[2].at)
    assert.deepEqual(captionCause(v, v.logCount!), { kind: 'entry', at: steals[2].at })
    if (viewer === 'corp' || viewer === 'spectator') assert.ok(!JSON.stringify(v).includes(held.uid))
  }
})

test('A restored Transport Monopoly payment owns the blocked success, while the original run grants the steal', () => {
  const p = sample('runner', x => x)
  p.corp.scored = ['transport_monopoly']
  p.corp.deck = ['greenmail']
  const { corp, runner } = puzzleDecks(p)
  const g = new Match(puzzleSeed(p), corp, runner, undefined, p, true)
  const monopoly = g.corp.scored[0]
  monopoly.counters.agenda = 2
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  step(g, 'continue')
  g.manualWindows.corp = true
  step(g, 'ability', monopoly)
  assert.equal(g.project('corp').phase, 'approach-server')
  const paid = g.frame()
  const resumed = reopen(g)
  step(resumed, 'continue')
  step(resumed, 'choice')
  for (const viewer of viewers) {
    const v = resumed.project(viewer)
    const payment = paid[viewer]!.logCount!
    const start = v.events!.find(e => e.kind === 'run' && e.start)!
    const steal = v.events!.find(e => e.kind === 'steal')!
    assert.deepEqual(captionCause(v, payment), { kind: 'card', id: monopoly.id, uid: monopoly.uid })
    assert.deepEqual(captionCause(v, payment + 1), { kind: 'entry', at: payment })
    assert.deepEqual(captionCause(v, steal.at), { kind: 'entry', at: start.at })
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
    const causes = [
      { kind: 'card', id: event.id, uid: event.uid, playAt: plays[0].at },
      { kind: 'card', id: virtuoso.id, uid: virtuoso.uid },
      { kind: 'card', id: event.id, uid: event.uid, playAt: plays[1].at },
    ]
    const replacements = v.events!.filter(e => e.kind === 'run' && e.replacement)
    assert.deepEqual(replacements.map(e => captionCause(v, e.at)), [causes[0], causes[2]])
    const accesses = v.events!.filter(e => e.kind === 'run' && e.access)
    assert.deepEqual(accesses.map(e => captionCause(v, e.at)), causes)
    assert.deepEqual(steals.map(e => captionCause(v, e.at)), causes)
    assert.equal(v.agendaWin?.at, steals[2].at)
  }
})
