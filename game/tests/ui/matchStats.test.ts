import assert from 'node:assert/strict'
import test from 'node:test'
import { playedMove, type PlaybackMove } from '../../engine/playbackMove.ts'
import { playbackTape, restorePlayback } from '../../engine/playback.ts'
import { replayFormatVersion, type Tape } from '../../protocol.ts'
import type { BoardEvent, Cascade, ResourceChange, View } from '../../types.ts'
import { matchStats } from '../../ui/table/matchStats.ts'
import { fixture } from '../rulings/corpRulingsHelpers.ts'

function tape(views: View[], perspective: Tape['perspective'] = 'omni', moves?: PlaybackMove[]): Tape {
  return { views, perspective, moves, version: 'test', formatVersion: replayFormatVersion, decisions: [], branch: 4 }
}

test('either seat sees post-setup draws even when the last mulligan and mandatory draw share a move', () => {
  const game = fixture()
  const frames = [game.frame()]
  const moves: PlaybackMove[] = [{ kind: 'opening' }]
  for (const kind of ['mulligan', 'mulligan', 'draw', 'credit', 'concede']) {
    const view = game.project(game.actingSeat)
    const key = kind === 'concede' ? kind : view.actions.find(a => a.kind === kind)!.key
    moves.push(playedMove(view, key))
    game.apply(view.side, key)
    frames.push(game.frame())
  }
  for (const seat of ['corp', 'runner', 'omni'] as const) {
    const recording = tape(frames.map(f => f[seat]!), seat, moves)
    const stats = matchStats(restorePlayback(playbackTape(recording)))!
    assert.equal(stats.corp.draws, 2)
    assert.equal(stats.runner.draws, 0)
    assert.equal(stats.corp.basicDraw, seat === 'runner' ? undefined : 1)
    assert.equal(stats.corp.basicCredit, seat === 'runner' ? undefined : 1)
    assert.equal(stats.runner.basicDraw, seat === 'corp' ? undefined : 0)
  }
  moves[3] = { kind: 'legacy', actor: 'corp', message: { key: 'Draw 1 card' } }
  const older = matchStats(tape(frames.map(f => f.omni!), 'omni', moves))!
  assert.equal(older.corp.basicDraw, undefined)
  assert.equal(older.corp.basicCredit, undefined)
  assert.equal(older.runner.basicDraw, 0)
})

test('a redirected run, interrupted ice and repeated split payments count once per occurrence', () => {
  const opening = fixture().project('omni')
  const ice = { id: 'palisade', uid: 'ice' }
  const payment: ResourceChange = { side: 'runner', kind: 'credits', amount: -1, reason: 'paid', source: 'Payment' }
  const cascade: Cascade = { seq: 1, ice, complete: false,
    rows: [{ status: 'broken', label: '' }, { status: 'resolving', label: '' }] }
  const events: BoardEvent[] = [
    { at: 1, kind: 'install', side: 'corp' },
    { at: 2, kind: 'play', side: 'runner', id: 'overclock' },
    { at: 3, kind: 'run', side: 'runner', start: { server: 'rd' } },
    { at: 4, kind: 'run', side: 'runner', redirect: { from: 'rd', fromIceAhead: 2, server: 'hq', iceAhead: 1 } },
    { at: 5, kind: 'run', side: 'runner', break: { ice, source: ice, indices: [0], live: 2, full: false } },
    { at: 6, kind: 'successfulRun', remote: false },
    { at: 7, kind: 'steal', side: 'runner', id: 'offworld_office', points: 2, from: 'hq' },
    { at: 8, kind: 'addToScore', side: 'runner', id: 'offworld_office', uid: 'other', points: 2 },
  ]
  const view = (n: number, patch: Partial<View>): View => ({
    ...opening, turn: 1, side: 'runner', active: 'runner', logCount: n, log: Array(n).fill(''),
    logMessages: [], events: events.slice(0, n), ...patch,
  })
  const views = [
    view(0, { turn: 0, side: 'corp', active: 'corp' }),
    view(1, { active: 'corp' }),
    view(5, { cascades: [cascade], resources: [payment, { ...payment, kind: 'storedCredits', amount: -2 }],
      runner: { ...opening.runner, credits: 9 } }),
    view(5, { side: 'corp', cascades: [{ ...cascade, complete: true, rows: [
      { status: 'skipped', label: '' }, { status: 'broken', label: '' }, { status: 'fired', label: '' },
    ] }], resources: [payment, { ...payment, kind: 'runCredits' },
      { ...payment, kind: 'runCredits', reason: 'expired' }, { ...payment, reason: undefined }] }),
    view(8, { winner: 'runner', runner: { ...opening.runner, points: 4 } }),
  ]
  const stats = matchStats(tape(views))!
  assert.deepEqual([stats.runs, stats.successfulRuns, stats.fired, stats.broken], [1, 1, 1, 1])
  assert.deepEqual(stats.runner, { spent: 5, nonPool: 3, draws: 0, plays: 1, installs: 0, agendas: 1 })
  assert.equal(stats.corp.installs, 1)
  assert.deepEqual(stats.agendas, [{ step: 4, turn: 1, side: 'runner', id: 'offworld_office', points: 2, server: 'HQ' }])

  const older = matchStats(tape(views.map(v => ({ ...v, receipts: undefined }))))!
  assert.equal(older.runner.spent, undefined)
  assert.equal(older.runs, undefined)
  assert.deepEqual(older.agendas, stats.agendas)
  assert.equal(matchStats(tape(views.slice(0, -1))), undefined)
  assert.equal(matchStats(tape([views[0], views[2], views[1], views[4]])), undefined)
})
