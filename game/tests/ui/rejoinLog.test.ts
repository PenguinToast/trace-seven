import assert from 'node:assert/strict'
import test from 'node:test'
import { packBoard } from '../../engine/playback.ts'
import { boardDelta } from '../../engine/playbackDelta.ts'
import { newLogMessages } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import { earlierReplaySteps, logTimes, projectLogPage, projectStep } from '../../ui/table/logHistory.ts'
import { logReceipts } from '../../ui/table/logReceipts.ts'
import { logRows } from '../../ui/table/breakLog.ts'
import { fixture, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

// Make the action under test the very first delta of a page. Real step
// numbers can have gaps when a player rewound before taking this action.
function rejoin(context: View, views: View[], near?: View['side'], times?: number[]) {
  let previous = packBoard(context)
  const page = {
    previous: { step: 2, board: previous },
    steps: views.map((view, i) => {
      const current = packBoard(view)
      const board = boardDelta(previous, current)
      previous = current
      return { step: i + 7, board, recordedAt: times?.[i] }
    }),
  }
  return projectLogPage(JSON.parse(JSON.stringify(page)), near)
}

test('A missed move stays undated until the log supplies each repeated action’s own time', () => {
  const g = fixture(true)
  step(g, 'keep')
  step(g, 'keep')
  const before = g.project('corp')
  step(g, 'credit')
  const first = g.project('corp')
  step(g, 'credit')
  const last = g.project('corp')
  const gap = projectStep(before, last, 8, 'live', false, 2000)
  assert.equal(gap.batch.recordedAt, undefined)
  const { history } = rejoin(before, [first, last], 'corp', [1000, 2000])
  const { captions } = logTimes(history, 0, last.logCount!)
  assert.equal(captions.get(before.logCount! - 1), undefined)
  assert.equal(captions.get(first.logCount! - 1), 1000)
  assert.equal(captions.get(last.logCount! - 1), 2000)
})

test('Rejoining after a later move restores campaign balances and only the visible draw faces', () => {
  const g = fixture(true)
  live(g, 'nico_campaign').counters.credit = 3
  step(g, 'keep')
  const before = g.frame()
  step(g, 'keep')
  const payout = g.frame()
  step(g, 'credit')
  for (const [seat, near] of [
    ['corp'], ['runner'], ['spectator', 'corp'], ['spectator', 'runner'], ['omni', 'corp'], ['omni', 'runner'],
  ] as const) {
    const after = g.project(seat)
    const { lines, history } = rejoin(before[seat]!, [payout[seat]!, after], near)
    assert.deepEqual(lines.map(l => l.raw), newLogMessages(before[seat], after).map(l => l.raw))
    const entries = logReceipts(lines, after.logCount, history.map(b => ({ ...b, rows: logRows(b) })))
    const at = lines.findIndex(l => l.raw === 'corp gains 3 credits · Nico Campaign') + 1
    assert.deepEqual(entries.get(at)?.[0].rows[0].deltas.map(d => d.amount), [-3, 3])
    const faces = [...entries.values()].flat().flatMap(r => r.rows.flatMap(row => row.faces ?? []))
    if (seat === 'corp' || seat === 'omni' && near === 'corp') assert.ok(faces.some(f => f.uid === payout.corp.corp.hand.at(-1)!.uid))
    else assert.deepEqual(faces, [])
  }
})

test('Seeking past a draw and flipping the omniscient replay preserve the selected seat’s draw details', () => {
  const g = fixture(true)
  step(g, 'keep')
  const before = g.project('omni')
  step(g, 'keep')
  const draw = g.project('omni')
  step(g, 'credit')
  const after = g.project('omni')
  const tape = [before, draw, after]
  for (const near of ['runner', 'corp', 'runner'] as const) {
    const current = projectStep(before, { ...draw, side: near }, 1, 'replay').batch
    const past = earlierReplaySteps(tape, 2, after.logCount!, near).find(b => b.step === 1)!
    assert.deepEqual(past.rows, current.rows)
    const dealt = past.rows.find(row => row.drawAt)!
    assert.equal(dealt.faces?.length, near === 'corp' ? 1 : 0)
    assert.ok(earlierReplaySteps(tape, 1, draw.logCount!, near).every(b => b.step < 1))
  }
})

test('A break at the page boundary stays grouped with a separate refund after rejoining', () => {
  const g = fixture(true)
  g.active = 'runner'
  live(g, 'karuna', 'hq')
  install(g, 'bukhgalter')
  start(g)
  const preRun = g.project('corp')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const before = g.frame()
  g.apply('runner', before.runner.actions.find(a => a.dynamic === 'auto-pump-and-break')!.key)
  // Skipping the encounter removes the context for grouping the break.
  // Show only the unread marker until the player opens the recovered log.
  const corp = g.project('corp')
  assert.deepEqual(projectStep(preRun, corp, 7, 'live', false).incoming, [])
  assert.deepEqual(projectStep(before.corp, corp, 7, 'live').incoming?.map(l => l.raw), [
    'Bukhgalter fully breaks Karunā · 4₡', 'runner gains 2 credits · Bukhgalter',
  ])
  assert.equal(projectStep(before.runner, g.project('runner'), 7, 'live').incoming, undefined)
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const { lines, history } = rejoin(before[seat]!, [g.project(seat)])
    assert.equal(history[0].breaks?.[0].caption.raw, 'Bukhgalter fully breaks Karunā · 4₡')
    assert.equal(lines.at(-1)?.raw, 'runner gains 2 credits · Bukhgalter')
    assert.equal(history[0].breaks?.[0].original.length, lines.length - 1)
  }
})

test('Each separate deposit precedes its payout with automatic or manual trigger order', () => {
  for (const manual of [false, true]) {
    const g = fixture(true)
    g.active = 'runner'
    for (let i = 0; i < 2; i++) install(g, 'side_hustle').counters.credit = 5
    start(g)
    g.manualWindows.runner = manual
    let before = g.project('runner')
    step(g, 'run')
    assert.equal(!!g.project('runner').reaction?.ordering, manual)
    if (manual) {
      before = g.project('runner')
      g.apply('runner', before.actions[0].key)
    }
    const view = g.project('runner')
    const { lines, history } = rejoin(before, [view])
    const entries = logReceipts(lines, view.logCount, history.map(b => ({ ...b, rows: logRows(b) })))
    const credits = [...entries].sort(([a], [b]) => a - b).flatMap(([, groups]) =>
      groups.flatMap(r => r.rows.flatMap(row => row.deltas.map(d => d.amount))))
    assert.deepEqual(credits, [1, 6, -6, 1, 6, -6])
  }
})

test('Interleaved silent deposits stay independent and preserve ledger order on rejoin', () => {
  const g = fixture(true)
  const a = install(g, 'side_hustle'), b = install(g, 'side_hustle')
  start(g)
  const before = g.project('runner')
  g.store(a, 1)
  g.store(b, 2)
  g.withdraw(a, 1, 'poolFirst')
  g.store(a, 3)
  g.withdraw(b, 2)
  g.withdraw(a, 3)
  const view = g.project('runner')
  const { lines, history } = rejoin(before, [view])
  const entries = logReceipts(lines, view.logCount, history)
  const deposits = [...entries].sort(([i], [j]) => i - j).flatMap(([at, groups]) =>
    groups.filter(r => r.standalone).flatMap(r => r.rows.flatMap(row =>
      row.deltas.map(d => [at, d.owner, d.amount]))))
  assert.deepEqual(deposits, [[0, 'bank', 1], [0, 'bank', 2], [1, 'bank', 3]])
})
