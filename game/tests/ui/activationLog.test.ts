import assert from 'node:assert/strict'
import test from 'node:test'
import { compactView, restoreView } from '../../engine/recordedMessages.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { earlierReplaySteps, projectStep } from '../../ui/table/logHistory.ts'
import { activationCaptions, logReceipts } from '../../ui/table/logReceipts.ts'
import { decline, move, start, yes } from '../puzzles/play.ts'

function activation() {
  const g = start(findPuzzle('replacement-cost')!, true)
  move(g, 'advance', 'azef_protocol')
  move(g, 'advance', 'azef_protocol')
  move(g, 'score', 'azef_protocol')
  move(g, 'select', 'palisade')
  move(g, yes)
  move(g, 'select', 'the_holo_man')
  move(g, /Server 2/)
  move(g, decline)
  const before = g.frame()
  move(g, 'ability', 'the_holo_man')
  const pending = g.frame()
  move(g, 'select', 'off_the_books')
  const after = g.frame()
  return (seat: 'corp' | 'runner' | 'spectator' | 'omni') => {
    const views = [before, pending, after].map(frame =>
      restoreView(JSON.parse(JSON.stringify(compactView(frame[seat]!)))))
    const steps = views.slice(1).map((v, i) => projectStep(views[i], v, i + 1, 'replay'))
    const lines = steps.flatMap(s => s.lines)
    const batches = steps.map(s => s.batch).reverse()
    const count = views[2].logCount!
    const receipts = logReceipts(lines, count, batches)
    return { views, lines, batches, count, receipts }
  }
}

test('A paid ability across a target choice renders once, retaining both payments and the separate effect', () => {
  const replay = activation()
  for (const seat of ['corp', 'runner', 'spectator', 'omni'] as const) {
    const { views, lines, count, batches, receipts } = replay(seat)
    const original = structuredClone(lines)
    assert.equal(lines.length, 3)
    assert.equal(activationCaptions(lines.slice(0, 1), count - 2, [batches[1]], new Map()).size, 0)
    const grouped = activationCaptions(lines, count, batches, receipts)
    assert.equal(grouped.size, 1, seat)
    assert.equal(grouped.get(0)?.raw, 'Corp spends 1 click and 4 credits · The Holo Man')
    assert.equal(receipts.get(2)?.[0].rows[0].deltas[0].amount, -4)
    assert.equal(batches[1].activationClicks?.[0].amount, -1)
    // Seeking back to the payment must keep the earlier click even when
    // its caption falls just outside the visible log.
    assert.deepEqual(earlierReplaySteps(views, 2, lines.length - 1), [batches[1]], seat)
    assert.deepEqual(lines, original)
  }
})

test('The public activation, not the caption, binds the debit across replay steps', () => {
  const { lines, count, batches, receipts } = activation()('corp')
  const render = () => activationCaptions(lines, count, batches, receipts)
  for (const line of lines) line.raw = 'changed caption'
  assert.equal(render().size, 1)
  const payment = lines[1]
  const action = payment.action!
  payment.action = { ...action, key: 'different-action' }
  assert.equal(render().size, 0)
  payment.action = { ...action, uid: 'different-copy' }
  assert.equal(render().size, 0)
  payment.action = action
  const charge = receipts.get(2)![0].rows[0].deltas[0]
  delete charge.action
  assert.equal(render().size, 0)
  charge.action = action
  lines[0].cause = { kind: 'hidden' }
  assert.equal(render().size, 0)
})
