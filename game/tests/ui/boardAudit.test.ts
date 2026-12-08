import assert from 'node:assert/strict'
import test from 'node:test'
import { summarizeChanges } from '../../ui/table/changeSummary.ts'
import { checkBoardDetails } from '../audit/boardAudit.ts'
import { add, fixture, live, start, step } from '../rulings/corpRulingsHelpers.ts'

test('A final payout must keep the trash and each draw with its own visible copies', () => {
  const g = fixture(true)
  live(g, 'nico_campaign').counters.credit = 3
  step(g, 'keep')
  const prior = g.frame()
  step(g, 'keep')
  for (const seat of ['corp', 'runner', 'spectator', 'omni'] as const) {
    const view = g.project(seat)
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
    const wrong = seat === 'corp' ? second.faces : g.project('corp').corp.hand.slice(-1)
    assert.throws(() => check(rows.map(r => r === first ? { ...r, faces: wrong } : r)), /Wrong or private/)
  }
})

test('A paid event keeps its destination on the play even when it pays out', () => {
  const g = fixture(true)
  g.active = 'runner'
  const card = add(g, 'sure_gamble')
  start(g)
  const previous = g.project('runner')
  step(g, 'play', card)
  const view = g.project('runner')
  const { rows } = summarizeChanges(previous, view)
  checkBoardDetails(previous, view, rows)
  assert.throws(() => checkBoardDetails(previous, view, rows.map(r => ({ ...r, destination: undefined }))), /destination/)
})
