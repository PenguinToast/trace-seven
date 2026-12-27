import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { advanceTotals, finishTotals, type TotalsState } from '../../engine/matchStats.ts'
import { playedMove, type PlaybackMove } from '../../engine/playbackMove.ts'
import { playbackTape, restorePlayback } from '../../engine/playback.ts'
import { replayFormatVersion, type Tape } from '../../protocol.ts'
import type { BoardEvent, Cascade, ResourceChange, View } from '../../types.ts'
import { matchStats, momentAt } from '../../ui/table/matchStats.ts'

const samples = examples('matchStats')

function tape(views: View[], perspective: Tape['perspective'] = 'omni', moves?: PlaybackMove[]): Tape {
  return { views, perspective, moves, version: 'test', formatVersion: replayFormatVersion, decisions: [], branch: 4 }
}

test('either seat sees post-setup draws even when the last mulligan and mandatory draw share a move', () => {
  const frames = [samples.frame('either-seat-sees-post-setup/frames')]
  const moves: PlaybackMove[] = [{ kind: 'opening' }]
  for (const [i, kind] of ['mulligan', 'mulligan', 'draw', 'credit', 'concede'].entries()) {
    const view = samples.view('either-seat-sees-post-setup/view', i)
    const key = kind === 'concede' ? kind : view.actions.find(a => a.kind === kind)!.key
    moves.push(playedMove(view, key))
    frames.push(samples.frame('either-seat-sees-post-setup/frame', i))
  }
  for (const seat of ['corp', 'runner', 'omni'] as const) {
    const recording = tape(frames.map(f => f[seat]!), seat, moves)
    const visible = restorePlayback(playbackTape(recording))
    const stats = matchStats(visible)!
    const withoutCaptions = visible.views.map(v => ({
      ...v, log: [], logMessages: undefined, logCount: undefined,
      events: v.events?.map(e => ({ ...e, at: 0, offset: undefined })),
    }))
    assert.deepEqual(matchStats({ ...visible, views: withoutCaptions }), stats)
    assert.equal(stats.corp.draws, 2)
    assert.equal(stats.runner.draws, 0)
    assert.equal(stats.corp.basicDraw, seat === 'runner' ? undefined : 1)
    assert.equal(stats.corp.basicCredit, seat === 'runner' ? undefined : 1)
    assert.equal(stats.runner.basicDraw, seat === 'corp' ? undefined : 0)
    // The server counts the actual choices before masking the opponent.
    // The scorecard reply supplies only aggregate counts for the hidden inputs.
    const opponentClicks = seat === 'omni' ? undefined : seat === 'corp'
      ? { basicDraw: 0, basicCredit: 0 } : { basicDraw: 1, basicCredit: 1 }
    const { agendas, ...expected } = matchStats(visible, opponentClicks)!
    let progress: TotalsState | undefined
    for (const [step, view] of recording.views.entries()) progress = advanceTotals(progress, view, moves[step])
    assert.deepEqual(finishTotals(progress!), expected)
  }
  moves[3] = { kind: 'legacy', actor: 'corp', message: { key: 'Draw 1 card' } }
  const older = matchStats(tape(frames.map(f => f.omni!), 'omni', moves))!
  assert.equal(older.corp.basicDraw, undefined)
  assert.equal(older.corp.basicCredit, undefined)
  assert.equal(older.runner.basicDraw, 0)
})

test('older scorecard branches keep independent silent event offsets and incomplete counts', () => {
  const start = samples.view('older-scorecard-branches-keep-independent/start')
  const first: BoardEvent = { at: 1, offset: 1, kind: 'install', side: 'corp', id: 'palisade' }
  const opening = { ...start, turn: 1, eventCount: undefined, logCount: 1, log: ['hidden'], events: [first] }
  const parent = advanceTotals(undefined, opening, { kind: 'opening' })
  const next = { ...opening, events: [first, { ...first, offset: 2 }] }
  const selected = advanceTotals(parent, next, { kind: 'credit', actor: 'corp' })
  assert.equal(finishTotals(selected).corp.installs, 2)
  assert.equal(finishTotals(selected).corp.basicCredit, 1)
  assert.doesNotMatch(JSON.stringify(selected), /hidden|palisade/)
  const replayed = advanceTotals(parent, opening, { kind: 'private', actor: 'runner' })
  assert.equal(finishTotals(replayed).corp.installs, 1)
  assert.equal(finishTotals(replayed).corp.basicCredit, 0)
  assert.equal(finishTotals(replayed).runner.basicDraw, undefined)
  const gap = advanceTotals(replayed, { ...opening, logCount: 10 }, { kind: 'draw', actor: 'corp' })
  const closed = advanceTotals(gap, { ...opening, logCount: 11 }, { kind: 'concede', actor: 'runner' })
  assert.deepEqual(finishTotals(closed), { corp: { basicCredit: 0, basicDraw: 1 }, runner: {} })
})

test('an old branch resumes onto an event cursor and counts identical events without captions', () => {
  const plant: BoardEvent = { at: 1, offset: 1, kind: 'install', side: 'corp', id: 'palisade' }
  const v = { ...samples.view('old-branch-resumes-onto-event/corp'), turn: 1, eventCount: undefined, logCount: 1, events: [plant] }
  const base = advanceTotals(undefined, v, { kind: 'opening' })
  const extra = { ...plant, offset: 2 }
  const resumed = { ...v, eventCount: 2, events: [plant, extra] }
  const move = { kind: 'credit', actor: 'corp' } as const
  const first = advanceTotals(base, resumed, move)
  assert.equal(first.logCount, undefined)
  assert.equal(first.eventCount, 2)
  assert.equal(finishTotals(first).corp.installs, 2)
  const next = { ...resumed, eventCount: 3, events: [extra], logCount: undefined, logMessages: undefined, log: [] }
  const second = advanceTotals(first, next, move)
  assert.equal(finishTotals(second).corp.installs, 3)
  assert.equal(finishTotals(advanceTotals(second, next, move)).corp.installs, 3)
  const gap = advanceTotals(first, { ...next, eventCount: 4 }, move)
  assert.deepEqual(finishTotals(gap).corp, { basicDraw: 0, basicCredit: 2 })
})

test('a redirected run, interrupted ice and repeated split payments count once per occurrence', () => {
  const opening = samples.view('redirected-run-interrupted-ice-and/opening')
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
    logMessages: [], eventCount: n, events: events.slice(0, n), ...patch,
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
  assert.deepEqual(stats.agendas, [
    { step: 4, turn: 1, side: 'runner', kind: 'steal', id: 'offworld_office', points: 2, server: 'HQ' },
    { step: 4, turn: 1, side: 'runner', kind: 'addToScore', id: 'offworld_office', points: 2, server: undefined },
  ])
  const repeated = [...views.slice(0, 4), { ...views[3], resources: undefined }, views[4]]
  assert.equal(matchStats(tape(repeated))!.fired, 1, 'a repeated completed cascade must not fire twice')
  const older = matchStats(tape(views.map(v => ({ ...v, receipts: undefined }))))!
  assert.equal(older.runner.spent, undefined)
  assert.equal(older.runs, undefined)
  assert.deepEqual(older.agendas, stats.agendas)
  assert.equal(matchStats(tape(views.slice(0, -1))), undefined)
  assert.equal(matchStats(tape([views[0], views[2], views[1], views[4]])), undefined)
})

test('score flags keep each signed receipt at its playback move, including delayed points and forfeits', () => {
  const start = { ...samples.view('score-flags-keep-each-signed/start'), turn: 1, eventCount: 0, events: [], log: [], statChanges: [] }
  const views: View[] = [start]
  function next(events: BoardEvent[], patch: Partial<View> = {}) {
    const v = views.at(-1)!
    views.push({ ...v, events: [...v.events!, ...events].slice(-3), eventCount: v.eventCount! + events.length,
      statChanges: [], ...patch })
  }
  const penalty: BoardEvent = { at: 100, kind: 'addToScore', side: 'runner', id: 'nightmare_archive', uid: 'a', points: -1 }
  next([{ at: 98, kind: 'score', side: 'corp', id: 'megaprix_qualifier', points: 1 },
    { at: 99, kind: 'turn', side: 'runner', turn: 2 }, penalty], { turn: 2 })
  next([{ ...penalty, uid: 'b' }], { statChanges: [
    { stat: 'points', side: 'corp', from: 1, to: 2, cause: { kind: 'card', id: 'megaprix_qualifier' } },
    { stat: 'goal', side: 'corp', from: 7, to: 6, cause: { kind: 'hidden' } },
  ] })
  next([{ at: 101, kind: 'forfeit', side: 'corp', id: 'megaprix_qualifier', points: -2 }])
  const steal: BoardEvent = { at: 200, kind: 'steal', side: 'runner', id: 'offworld_office', points: 2 }
  next([steal, { ...steal }], { winner: 'runner', agendaWin: { source: steal.id, previous: 0, event: 7 },
    statChanges: [{ stat: 'points', side: 'corp', from: 0, to: 1, cause: { kind: 'hidden' } }] })
  const { corp, runner, agendas } = matchStats(tape(views, 'runner'))!
  assert.deepEqual([corp.agendas, runner.agendas], [1, 2])
  assert.deepEqual(agendas.map(a => [a.step, a.turn, a.kind, a.points]), [
    [1, 1, 'score', 1], [1, 2, 'addToScore', -1], [2, 2, 'addToScore', -1],
    [2, 2, 'points', 1], [3, 2, 'forfeit', -2], [4, 2, 'steal', 2], [4, 2, 'steal', 2], [4, 2, 'points', 1],
  ])
  assert.equal(agendas[3].id, 'megaprix_qualifier')
  assert.equal(agendas[7].id, undefined)
  assert.deepEqual(agendas.filter(a => a.decisive), [agendas[6]])
  assert.equal(momentAt(agendas, 4), agendas[6])
  // Same print, same caption. A stable reference can identify either
  // steal even when intervening activity has rolled out of the window.
  const final = views.at(-1)!
  const first = 'first_steal_key'
  final.events = [{ ...steal, eventId: first }, { ...steal, eventId: 'later_steal_key' }]
  final.agendaWin!.event = first
  const linked = matchStats(tape(views, 'runner'))!.agendas
  assert.deepEqual(linked.filter(a => a.decisive), [linked[5]])
  final.agendaWin!.event = 'other_steal_key'
  assert.equal(matchStats(tape(views, 'runner'))!.agendas.some(a => a.decisive), false)
})
