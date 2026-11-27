import test from 'node:test'
import assert from 'node:assert/strict'
import { changeHistory, seatSummary, summarizeChanges, type ChangeStep } from '../../ui/table/changeSummary.ts'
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
  const { visible } = seatSummary([{ step: 2, turn: after.turn, rows, mode: 'live' }], 'runner')
  assert.equal(visible[0].label, 'Remove tag')
  assert.deepEqual(visible[0].deltas.map(d => [d.kind, d.amount]), [['credits', -2], ['tags', -1]])
  assert.equal(visible[1].label, refund.card.title)
  assert.deepEqual(rows.filter(r => r.label === 'Balance change').map(r => r.deltas[0].amount), [1])
})

test('A draw never inherits the credit change from an earlier action', () => {
  const g = fixture()
  g.active = 'runner'
  start(g)
  const before = g.project('corp')
  step(g, 'credit')
  const paid = g.project('corp')
  step(g, 'draw')
  const drawn = g.project('corp')
  const history = [
    { step: 2, turn: drawn.turn, rows: summarizeChanges(paid, drawn).rows, mode: 'live' as const },
    { step: 1, turn: paid.turn, rows: summarizeChanges(before, paid).rows, mode: 'live' as const },
  ]
  const { visible } = seatSummary(history, 'runner')
  assert.match(visible[0].label, /^Draws /)
  assert.deepEqual(visible.flatMap(r => r.deltas), [])
  assert.equal(history[1].rows[0].deltas[0].amount, 1)
})

test('Both seat summaries remain in Recent changes through a long sequence of one-sided decisions', () => {
  const shared: ChangeStep = {
    step: 1, turn: 1, mode: 'live',
    rows: [
      { side: 'corp', label: 'Rezzed Ping', deltas: [] },
      { side: 'runner', label: 'Ping', deltas: [{ side: 'runner', source: 'Ping', kind: 'tags', amount: 1 }] },
    ],
  }
  let history = changeHistory([], shared)
  for (let step = 2; step <= 41; step++) {
    history = changeHistory(history, { ...shared, step, rows: [shared.rows[0]] })
  }
  assert.equal(seatSummary(history, 'runner').batch, shared)
  assert.equal(seatSummary(history, 'corp').batch?.step, 41)
  assert.deepEqual(history.map(b => b.step), [...Array.from({ length: 20 }, (_, i) => 41 - i), 1])
  assert.equal(changeHistory(history, { ...shared, step: 42, rows: [] }), history)

  const next = { ...shared, step: 43 }
  history = changeHistory(history, next)
  assert.ok(!history.includes(shared))
  assert.equal(history.filter(b => b === next).length, 1)
  assert.equal(seatSummary(history, 'runner').batch, next)
  assert.equal(seatSummary(history, 'corp').batch, next)
})

test('A fresh perspective or an earlier replay decision drops private draw details', () => {
  const draw: ChangeStep = {
    step: 8, turn: 1, mode: 'live',
    rows: [{ side: 'corp', label: 'Draws 1 card', deltas: [], drawn: [{ uid: 'mine', id: 'ping' }] }],
  }
  const publicDraw: ChangeStep = { ...draw, mode: 'history', rows: [{ ...draw.rows[0], drawn: undefined }] }
  assert.deepEqual(changeHistory([draw], publicDraw), [publicDraw])
  assert.deepEqual(changeHistory([draw], { step: 1, turn: 1, mode: 'replay', rows: [] }), [])
})
