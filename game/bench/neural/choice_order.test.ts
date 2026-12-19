import assert from 'node:assert/strict'
import test from 'node:test'
import type { Action } from '../../types.ts'
import { partition, permutation } from './choice_order.ts'

test('Rank equal answers independently of other options, subroutine effects and final source links', () => {
  const moves: Action[] = Array.from({ length: 6 }, (_, i) => ({ kind: 'choice', key: String(i), label: 'A' }))
  moves[1].subIndex = 0
  moves[2].accessUid = 'first'
  moves[4].accessUid = 'second'
  const rows = moves.map((_, i) => {
    const row = Array<number>(36).fill(0)
    row[21] = i + 1
    if (i === 2 || i === 4) row[2] = 7
    return row
  })
  assert.deepEqual(partition(moves, rows), [[0, 3, 5], [2, 4]])
  rows[4][2] = 9
  const groups = partition(moves, rows)
  assert.deepEqual(groups, [[0, 3, 5]])
  assert.deepEqual(permutation(moves.length, groups), [0, 4, 3, 2, 1, 5])
})
