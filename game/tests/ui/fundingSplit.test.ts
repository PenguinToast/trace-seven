import assert from 'node:assert/strict'
import test from 'node:test'
import type { Funding } from '../../types.ts'
import { adjustSplit, type Split } from '../../ui/table/fundingSplit.ts'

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
