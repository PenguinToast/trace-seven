import assert from 'node:assert/strict'
import test from 'node:test'
import type { Action } from '../../types.ts'
import { category, exclusivePairs, ties } from './choice_equivalence.ts'

const moves: Action[] = ['a', 'b'].map(card => ({ kind: 'choice', key: card, card, label: 'Select' }))

function piece(host = 0) {
  const row = Array<number>(32).fill(0)
  row[0] = 1
  row[1] = 13
  row[20] = host
  return row
}
function choice(source = 0) {
  const row = Array<number>(36).fill(0)
  row[1] = 20
  row[2] = source
  return row
}

test('Nested and overlapping groups count only the pairs that one encoder separates', () => {
  const triple = [[0, 1, 2]]
  const pair = [[0, 1]]
  assert.equal(exclusivePairs(pair, triple), 0)
  assert.equal(exclusivePairs(triple, pair), 2)
  assert.equal(exclusivePairs(triple, []), 3)
  assert.equal(exclusivePairs(triple, [[2, 1, 0]]), 0)
  assert.equal(exclusivePairs([[1, 2], [0, 3, 4]], [[0, 1, 3], [2, 4]]), 3)
})

test('Copy addresses resolve to the same features only with matching status and incoming messages', () => {
  const menu = { board: [piece(), piece()], actions: [choice(1), choice(2)] }
  const check = () => ties('compact9', moves, menu)
  assert.deepEqual(check(), { exact: [], effective: [[0, 1]], ordered: [] })
  assert.equal(category(moves), 'copies')
  menu.board[0][18] = 1
  assert.deepEqual(check().effective, [])
  menu.board[0][18] = 0
  menu.board.push(piece(1))
  assert.deepEqual(check().effective, [])
  menu.board.push(piece(2))
  assert.deepEqual(check().effective, [[0, 1]])
  menu.actions[1][2] = 0
  assert.deepEqual(check().effective, [])
})

test('Equal answers, structured choices and local ordinal fallbacks are counted separately', () => {
  for (const profile of ['compact9', 'full2'] as const) {
    const menu = { board: [], actions: [choice(), choice()] }
    const check = () => ties(profile, moves, menu)
    assert.deepEqual(check(), { exact: [[0, 1]], effective: [[0, 1]], ordered: [] })
    menu.actions.forEach((row, i) => {
      if (profile === 'full2') row[23] = 33 + i
      else row[21] = 1 + i
    })
    assert.deepEqual(check(), { exact: [], effective: [], ordered: [[0, 1]] })
    menu.actions[0][24] = 2
    assert.deepEqual(check().ordered, [])
  }
  assert.equal(category([moves[0], { ...moves[0], key: 'other', label: 'Decline' }]), 'wording')
  assert.equal(category([moves[0], { ...moves[1], mode: 'decline' }]), 'structured')
})
