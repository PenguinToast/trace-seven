import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { packBoard } from '../../engine/playback.ts'
import { boardDelta } from '../../engine/playbackDelta.ts'
import { newLogMessages } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import { earlierReplaySteps, logTimes, projectLogPage, projectStep } from '../../ui/table/logHistory.ts'
import { logReceipts } from '../../ui/table/logReceipts.ts'
import { logRows } from '../../ui/table/breakLog.ts'

const samples = examples('rejoinLog')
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
  const before = samples.view('missed-move-stays-undated-until/before')
  const first = samples.view('missed-move-stays-undated-until/first')
  const last = samples.view('missed-move-stays-undated-until/last')
  const gap = projectStep(before, last, 8, 'live', false, 2000)
  assert.equal(gap.batch.recordedAt, undefined)
  const { history } = rejoin(before, [first, last], 'corp', [1000, 2000])
  const { captions } = logTimes(history, 0, last.logCount!)
  assert.equal(captions.get(before.logCount! - 1), undefined)
  assert.equal(captions.get(first.logCount! - 1), 1000)
  assert.equal(captions.get(last.logCount! - 1), 2000)
})

test('Rejoining after a later move restores campaign balances and only the visible draw faces', () => {
  const before = samples.frame('rejoining-after-later-move-restores/before')
  const payout = samples.frame('rejoining-after-later-move-restores/payout')
  for (const [index, [seat, near]] of ([
    ['corp'], ['runner'], ['spectator', 'corp'], ['spectator', 'runner'], ['omni', 'corp'], ['omni', 'runner'],
  ] as const).entries()) {
    const after = samples.view('rejoining-after-later-move-restores/after', index)
    const { lines, history } = rejoin(before[seat]!, [payout[seat]!, after], near)
    assert.deepEqual(lines.map(l => l.raw), newLogMessages(before[seat], after).map(l => l.raw))
    const entries = logReceipts(lines, after.logCount, history.map(b => ({ ...b, rows: logRows(b) })))
    const at = lines.findIndex(l => l.raw === 'Corp gains 3 credits · Nico Campaign') + 1
    assert.deepEqual(entries.get(at)?.[0].rows[0].deltas.map(d => d.amount), [-3, 3])
    const faces = [...entries.values()].flat().flatMap(r => r.rows.flatMap(row => row.faces ?? []))
    if (seat === 'corp' || seat === 'omni' && near === 'corp') assert.ok(faces.some(f => f.uid === payout.corp.corp.hand.at(-1)!.uid))
    else assert.deepEqual(faces, [])
  }
})

test('Seeking past a draw and flipping the omniscient replay preserve the selected seat’s draw details', () => {
  const before = samples.view('seeking-past-draw-and-flipping/before')
  const draw = samples.view('seeking-past-draw-and-flipping/draw')
  const after = samples.view('seeking-past-draw-and-flipping/after')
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
  const preRun = samples.view('break-the-page-boundary-stays/preRun')
  const before = samples.frame('break-the-page-boundary-stays/before')
  // Skipping the encounter removes the context for grouping the break.
  // Show only the unread marker until the player opens the recovered log.
  const corp = samples.view('break-the-page-boundary-stays/corp')
  assert.deepEqual(projectStep(preRun, corp, 7, 'live', false).incoming, [])
  assert.deepEqual(projectStep(before.corp, corp, 7, 'live').incoming?.map(l => l.raw), [
    'Bukhgalter fully breaks Karunā · 4₡', 'Runner gains 2 credits · Bukhgalter',
  ])
  assert.equal(projectStep(before.runner, samples.view('break-the-page-boundary-stays/runner'), 7, 'live').incoming, undefined)
  for (const [index, seat] of (['corp', 'runner', 'spectator'] as const).entries()) {
    const { lines, history } = rejoin(before[seat]!, [samples.view('break-the-page-boundary-stays/view', index)])
    assert.equal(history[0].breaks?.[0].caption.raw, 'Bukhgalter fully breaks Karunā · 4₡')
    assert.equal(lines.at(-1)?.raw, 'Runner gains 2 credits · Bukhgalter')
    assert.equal(history[0].breaks?.[0].original.length, lines.length - 1)
  }
})

test('Each separate deposit precedes its payout with automatic or manual trigger order', () => {
  for (const [index, manual] of [false, true].entries()) {
    const run = samples.view('each-separate-deposit-precedes-its/runner', index)
    assert.equal(!!run.reaction?.ordering, manual)
    const before = manual ? run : samples.view('each-separate-deposit-precedes-its/before', index)
    const view = samples.view('each-separate-deposit-precedes-its/view', index)
    const { lines, history } = rejoin(before, [view])
    const entries = logReceipts(lines, view.logCount, history.map(b => ({ ...b, rows: logRows(b) })))
    const credits = [...entries].sort(([a], [b]) => a - b).flatMap(([, groups]) =>
      groups.flatMap(r => r.rows.flatMap(row => row.deltas.map(d => d.amount))))
    assert.deepEqual(credits, [1, 6, -6, 1, 6, -6])
  }
})

test('Interleaved silent deposits stay independent and preserve ledger order on rejoin', () => {
  const before = samples.view('interleaved-silent-deposits-stay-independent/before')
  const view = samples.view('interleaved-silent-deposits-stay-independent/view')
  const { lines, history } = rejoin(before, [view])
  const entries = logReceipts(lines, view.logCount, history)
  const deposits = [...entries].sort(([i], [j]) => i - j).flatMap(([at, groups]) =>
    groups.filter(r => r.standalone).flatMap(r => r.rows.flatMap(row =>
      row.deltas.map(d => [at, d.owner, d.amount]))))
  assert.deepEqual(deposits, [[0, 'bank', 1], [0, 'bank', 2], [1, 'bank', 3]])
})
