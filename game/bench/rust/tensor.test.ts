import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { encode } from '../neural/encode2.ts'
import { observation, words } from './tensor.ts'

test('The packed policy frame matches the original wire layout for full and compact observations', () => {
  const corp = decks['starter-corp'], runner = decks['starter-runner']
  const game = new Match('packed', corp, runner)
  const v = game.project(game.actingSeat)
  const other = v.side === 'corp' ? runner.cards : corp.cards
  const previous = observation(v, other).actions[0]
  for (const row of [encode(v, other, {}, previous), observation(v, other, previous),
    observation(v, other, previous, true, true, true)]) {
    const { board, actions, state } = row
    const expected = Int16Array.from([board.length, actions.length, -1, 0, ...state,
      ...board.flat(), ...actions.flat(), ...board.map(() => -1)])
    assert.deepEqual(words(row), expected)
  }
})

test('Malformed rows cannot shift adjacent features or silently supply zeroes', () => {
  const vector = (n: number) => Array<number>(n).fill(1)
  const row = { state: vector(48), board: [vector(32)], actions: [vector(36)] }
  assert.throws(() => words({ ...row, board: [vector(31), vector(33)] }), /width/)
  assert.throws(() => words({ ...row, state: vector(47), actions: [vector(37)] }), /width/)
  assert.throws(() => words({ ...row, actions: [Array<number>(36)] }), /feature/)
  assert.throws(() => words({ ...row, actions: [] }), /counts/)
  assert.throws(() => words({ ...row, board: Array(32768).fill(row.board[0]) }), /counts/)
})
