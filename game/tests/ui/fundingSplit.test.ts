import assert from 'node:assert/strict'
import test from 'node:test'
import type { Funding } from '../../types.ts'
import { adjustSplit, clearedSplit, paymentRanges, unassigned, type Split } from '../../ui/table/fundingSplit.ts'

test('clearing preserves earlier commitments and lets each source contribute independently up to the unpaid amount', () => {
  const payment: Funding = { cost: 5, reason: 'Install', sources: [
    { kind: 'run', total: 3, assigned: 1 },
    { kind: 'card', uid: 'one', total: 2, suggested: 0 },
    { kind: 'pool', total: 6, suggested: 4 },
  ] }
  let split = clearedSplit(payment)
  assert.deepEqual(split.amounts, [1, 0, 0])
  // The pool ultimately owes at least two, but can start from zero.
  assert.deepEqual(paymentRanges(payment, split)[2], { min: 0, max: 4 })
  split = adjustSplit(payment, split, 1, 1)
  assert.equal(unassigned(payment, split), 3)
  split = adjustSplit(payment, split, 2, 3)
  assert.equal(unassigned(payment, split), 0)
  assert.deepEqual(adjustSplit(payment, split, 1, 2).amounts, [1, 1, 3])
  split = adjustSplit(payment, split, 2, 2)
  assert.equal(unassigned(payment, split), 1)
  assert.deepEqual(adjustSplit(payment, split, 1, 2).amounts, [1, 2, 2])
})

test('every legal split is reachable without disturbing earlier edits or a saved assignment', () => {
  const payment: Funding = { cost: 8, reason: 'Payment', sources: [
    { kind: 'run', total: 3, assigned: 1 },
    { kind: 'card', uid: 'one', total: 4 },
    { kind: 'card', uid: 'two', total: 2 },
    { kind: 'card', uid: 'three', total: 3 },
    { kind: 'pool', total: 5 },
  ] }
  for (let a = 0; a <= 4; a++) for (let b = 0; b <= 2; b++) for (let c = 0; c <= 3; c++) {
    const pool = 7 - a - b - c
    if (pool < 0 || pool > 5) continue
    const want = [1, a, b, c, pool]
    for (const order of [[1, 2, 3], [4, 3, 2], [3, 1, 4]]) {
      let split: Split = { amounts: [1, 4, 2, 1, 0], edited: [] }
      for (const i of order) {
        split = adjustSplit(payment, split, i, want[i])
        assert.equal(split.amounts.reduce((sum, n) => sum + n), payment.cost)
      }
      assert.deepEqual(split.amounts, want)
    }
  }
})
