import test from 'node:test'
import assert from 'node:assert/strict'
import { seatSummary, summarizeChanges } from '../../ui/table/changeSummary.ts'
import { fixture, install, start, step } from '../rulings/corpRulingsHelpers.ts'

test('Tag removal keeps the basic payment separate from a refund, even across a missed decision', () => {
  const g = fixture()
  const refund = install(g, 'valentina_ferreira_carvalho')
  g.active = 'runner'
  g.runner.tags = 1
  start(g)
  const before = g.project('corp')
  step(g, 'credit')
  step(g, 'remove-tag')
  const after = g.project('corp')
  assert.equal(after.runner.credits, before.runner.credits)
  const { rows } = summarizeChanges(before, after)
  const { visible } = seatSummary([{ step: 2, turn: after.turn, rows }], 'runner')
  assert.equal(visible[0].row.label, 'Remove tag')
  assert.deepEqual(visible[0].row.deltas.map(d => [d.kind, d.amount]), [['credits', -2], ['tags', -1]])
  assert.equal(visible[1].row.label, refund.card.title)
  assert.deepEqual(rows.filter(r => r.label === 'Balance change').map(r => r.deltas[0].amount), [1])
})
