import assert from 'node:assert/strict'
import test from 'node:test'
import { captionCause } from '../../engine/recordedLinks.ts'
import * as L from '../../engine/logMessages.ts'
import type { View } from '../../types.ts'
import { add, agenda, exercise, fixture, identity, start, step } from '../rulings/corpRulingsHelpers.ts'
import { compactView, restoreView } from '../../engine/recordedMessages.ts'

const viewers = ['runner', 'corp', 'omni', 'spectator'] as const
const result = (v: View) => v.logMessages!.findLast(line => line.kind === 'result')!.cause

test('Extra captions in either perspective do not change action identity or the winning outcome', () => {
  function finish(extra: boolean) {
    const g = fixture(true)
    g.corp.extraPoints = g.goal - 1
    g.runner.tags = 1
    const op = add(g, 'backroom_machinations')
    start(g)
    if (extra) {
      g.log(L.source(op, L.card(op)), 'corp')
      g.log(L.turn(g.turn, 'corp'))
    }
    step(g, 'play', op)
    const play = g.moveOutcomes.find(e => e.kind === 'play')!.action!
    assert.equal(play.uid, op.uid)
    assert.deepEqual(g.moveOutcomes.find(e => e.kind === 'addToScore')!.action, play)
    for (const viewer of viewers) assert.deepEqual(g.project(viewer).resultAction, play)
    return play
  }
  assert.deepEqual(finish(true), finish(false))
})

test('R&D exhaustion belongs to the attempted draw, including an operation with a private log offset', () => {
  const g = fixture(true)
  const op = add(g, 'sprint')
  g.log(L.source(op, L.card(op)), 'corp')
  g.corp.deck.length = 2
  assert.throws(() => exercise(g.play(op)), () => g.winCondition === 'exhaustion')
  for (const viewer of viewers) {
    const v = g.project(viewer)
    assert.equal(v.failedDraw, 3)
    const playAt = v.events!.find(e => e.kind === 'play' && e.uid === op.uid)!.at
    assert.deepEqual(result(v), { kind: 'card', id: op.id, uid: op.uid, playAt })
  }
})

test('A win by adding an operation to the score area keeps its play link and grants no steal or score', () => {
  const g = fixture(true)
  g.corp.extraPoints = g.goal - 1
  g.runner.tags = 1
  const op = add(g, 'backroom_machinations')
  start(g)
  step(g, 'play', op)
  assert.equal(g.winCondition, 'points')
  for (const viewer of viewers) {
    const v = restoreView(compactView(g.project(viewer)))
    const playAt = v.events!.find(e => e.kind === 'play' && e.uid === op.uid)!.at
    const added = v.events!.find(e => e.kind === 'addToScore')!
    assert.equal(v.agendaWin, undefined)
    assert.deepEqual(result(v), { kind: 'entry', at: added.at })
    assert.deepEqual(captionCause(v, added.at), { kind: 'card', id: op.id, uid: op.uid, playAt })
  }
})

test('Vacheron and Issuaq win on the counter receipt that changes the points or goal', () => {
  for (const side of ['runner', 'corp'] as const) {
    const g = fixture(true)
    g[side].extraPoints = g.goal - 3
    const source = side === 'runner' ? add(g, 'project_vacheron') : identity(g, 'issuaq_adaptics_sustaining_diversity')
    if (side === 'runner') {
      g.active = side
      exercise(g.agenda(source, side))
      source.counters.agenda = 1
      assert.throws(() => exercise(g.emit('turnStart')), () => g.winner === side)
    } else {
      const scored = agenda(g, 'offworld_office')
      g.serial++
      assert.throws(() => exercise(g.score(scored)), () => g.winner === side)
    }
    for (const viewer of viewers) {
      const v = g.project(viewer)
      const counter = v.boardReceipts!.findLast(r => r.kind === 'counter' && r.uid === source.uid)!
      assert.equal(v.agendaWin, undefined)
      assert.deepEqual(result(v), { kind: 'entry', at: counter.at })
      assert.deepEqual(captionCause(v, counter.at), { kind: 'card', id: source.id, uid: source.uid })
      assert.equal(counter.action?.uid, source.uid)
      assert.deepEqual(v.resultAction, counter.action)
    }
  }
})
