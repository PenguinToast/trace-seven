import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { summarizeChanges } from '../../ui/table/changeSummary.ts'
import { checkBoardDetails } from '../audit/boardAudit.ts'

const samples = examples('boardAudit')

test('A final payout must keep the trash and each draw with its own visible copies', () => {
  const prior = samples.frame('final-payout-must-keep-the/prior')
  for (const seat of ['corp', 'runner', 'spectator', 'omni'] as const) {
    const view = samples.view('final-payout-must-keep-the/view', ['corp', 'runner', 'spectator', 'omni'].indexOf(seat))
    const previous = { ...prior[seat]!, side: view.side }
    const { rows } = summarizeChanges(previous, view)
    const check = (input: typeof rows) => checkBoardDetails(previous, view, input)
    check(rows)
    const [trash, first, second] = rows.filter(r => !r.deltas.length)
    for (const target of [trash, first, second]) {
      assert.throws(() => check(rows.filter(r => r !== target)), /Missing/)
      assert.throws(() => check([...rows, target]), /duplicated/)
      assert.throws(() => check(rows.map(r => r === target ? { ...r, logAt: rows[0].logAt } : r)), /Misplaced|Missing/)
    }
    const missing = { ...view, events: view.events?.filter(e => e.at !== first.drawAt) }
    assert.throws(() => checkBoardDetails(previous, missing, rows.filter(r => r !== first)), /disagree/)
    const wrong = seat === 'corp' ? second.faces : samples.view('final-payout-must-keep-the/wrong').corp.hand.slice(-1)
    assert.throws(() => check(rows.map(r => r === first ? { ...r, faces: wrong } : r)), /Wrong or private/)
  }
})

test('A paid event keeps its destination on the play even when it pays out', () => {
  const previous = samples.view('paid-event-keeps-its-destination/previous')
  const view = samples.view('paid-event-keeps-its-destination/view')
  const { rows } = summarizeChanges(previous, view)
  checkBoardDetails(previous, view, rows)
  assert.throws(() => checkBoardDetails(previous, view, rows.map(r => ({ ...r, destination: undefined }))), /destination/)
})
