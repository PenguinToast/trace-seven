import assert from 'node:assert/strict'
import test from 'node:test'
import { packBoard } from '../../engine/playback.ts'
import { boardDelta } from '../../engine/playbackDelta.ts'
import { newLogMessages } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import { projectLogPage } from '../../ui/table/logHistory.ts'
import { logReceipts } from '../../ui/table/logReceipts.ts'
import { logRows } from '../../ui/table/breakLog.ts'
import { fixture, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

// Make the action under test the very first delta of a page. Real step
// numbers can have gaps when a player rewound before taking this action.
function rejoin(context: View, views: View[], near?: View['side']) {
  let previous = packBoard(context)
  const page = {
    previous: { step: 2, board: previous },
    steps: views.map((view, i) => {
      const current = packBoard(view)
      const board = boardDelta(previous, current)
      previous = current
      return { step: i + 7, board }
    }),
  }
  return projectLogPage(JSON.parse(JSON.stringify(page)), near)
}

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

test('A break at the page boundary stays grouped with a separate refund after rejoining', () => {
  const g = fixture(true)
  g.active = 'runner'
  live(g, 'karuna', 'hq')
  install(g, 'bukhgalter')
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const before = g.frame()
  g.apply('runner', before.runner.actions.find(a => a.dynamic === 'auto-pump-and-break')!.key)
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const { lines, history } = rejoin(before[seat]!, [g.project(seat)])
    assert.equal(history[0].breaks?.[0].caption.raw, 'Bukhgalter fully breaks Karunā · 4₡')
    assert.equal(lines.at(-1)?.raw, 'runner gains 2 credits · Bukhgalter')
    assert.equal(history[0].breaks?.[0].original.length, lines.length - 1)
  }
})
