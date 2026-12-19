import assert from 'node:assert/strict'
import test from 'node:test'
import type { Action, BoardEvent, Face } from '../../types.ts'
import { augmented, statuses, TurnLinks } from './copy_status.ts'

const actions: Action[] = ['a', 'b'].map(card => ({ kind: 'choice', key: card, card, label: 'Choose' }))
function row(source: number, host = 0) {
  const r = Array<number>(32).fill(0)
  r[2] = source
  r[20] = host
  return r
}
const menu = { board: [row(0), row(0)], actions: [row(1), row(2)] }

test('A spent limit separates copies and ordered vectors also expose which ability was used', () => {
  const face = (uid: string, a: boolean, b: boolean): Face => ({ uid,
    turnLimits: [{ used: a, label: uid }, { used: b, label: 'second' }] })
  const faces = new Map([[1, face('a', true, false)], [2, face('b', false, false)]])
  const check = (key: 'spent' | 'limits') =>
    augmented('compact9', { actions }, menu, statuses({ actions }, faces), key)
  assert.deepEqual(check('spent'), [])
  faces.set(2, face('b', false, true))
  assert.deepEqual(check('spent'), [[0, 1]])
  assert.deepEqual(check('limits'), [])
  faces.set(2, face('b', true, false))
  assert.deepEqual(check('limits'), [[0, 1]]) // differing labels and handles do not count
})

test('Typed use requires the exact visible copy and a contiguous suffix back to this turn', () => {
  const faces = new Map([[1, { uid: 'a' }], [2, { uid: 'b' }]])
  const turn: BoardEvent = { kind: 'turn', at: 1, side: 'runner', turn: 3 }
  const use = (uid: string): BoardEvent => ({ kind: 'play', side: 'runner', at: 1, id: 'effect',
    action: { kind: 'ability', key: 'ability', uid, id: 'same-print' } })
  const check = (...events: BoardEvent[]) =>
    augmented('compact9', { actions }, menu, statuses({ actions, events }, faces), 'activated')
  assert.deepEqual(check(use('a')), [[0, 1]])
  assert.deepEqual(check(use('a'), turn, use('elsewhere')), [[0, 1]])
  assert.deepEqual(check(turn, use('b')), [])
  assert.deepEqual(check(turn, use('a'), use('b')), [[0, 1]])
})

test('Ordinal tracking outlives the visible suffix and forgets on gaps, rewinds or new turns', () => {
  const memory = new TurnLinks()
  const turn: BoardEvent = { kind: 'turn', at: 0, side: 'runner', turn: 3 }
  const use = (uid: string): BoardEvent => ({ kind: 'play', side: 'runner', at: 0, id: 'effect',
    action: { kind: 'ability', key: 'ability', uid, id: 'same-print' } })
  const read = (eventCount: number, ...events: BoardEvent[]) => memory.observe({ eventCount, events })
  assert.deepEqual(read(2, turn, use('a')), new Set(['a']))
  assert.deepEqual(read(3, use('b')), new Set(['a', 'b']))
  assert.deepEqual(read(3, use('b')), new Set(['a', 'b']))
  assert.equal(read(5, use('c')), undefined)
  assert.deepEqual(read(7, turn, use('d')), new Set(['d']))
  assert.equal(read(3, use('d')), undefined)
  assert.deepEqual(read(4, turn), new Set())
  assert.throws(() => memory.observe({ events: [] }), /structured event count/)
})

test('A distinct incoming child can separate its hosts without identifying slots by address', () => {
  const faces = new Map<number, Face>([[3, { uid: 'c', installedThisTurn: true }], [4, { uid: 'd' }]])
  const status = statuses({ actions }, faces)
  const board = [...menu.board, row(0, 1), row(0, 2)]
  const check = () => augmented('full2', { actions }, { ...menu, board }, status, 'installed')
  assert.deepEqual(check(), [])
  board[2][20] = board[3][20] = 0
  assert.deepEqual(check(), [[0, 1]])
})
