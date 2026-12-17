import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { basics } from '../../engine/actions.ts'
import { decisionView } from '../../tests/ai/pilot.ts'
import { fixture, put } from '../../tests/rulings/rigCases.ts'
import type { View } from '../../types.ts'
import { encode } from '../neural/encode2.ts'
import { RunHistory, observation, words } from './tensor.ts'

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

function historyView() {
  const game = fixture()
  put(game, 'spin_doctor', 'new')
  return decisionView(game, { phase: 'action', side: 'runner', options: basics(game, 'runner', []) })
}

test('Runner history counts observed target changes and reaches, never Corp observations', () => {
  const v = historyView(), history = new RunHistory(), list = decks['starter-corp'].cards
  const observe = (server?: string, phase = 'initiation') => {
    const view: View = { ...v, phase: server ? 'choice' : 'action', run: server ? { server, phase, position: 0 } : undefined }
    const row = observation(view, list, undefined, true, true, true, history)
    return row.board.filter(b => b[1] === 14).map(b => b.slice(16, 19))
  }
  assert.deepEqual(observe('hq')[0], [1, 0, 0])
  // An interleaved Corp prompt must neither reset nor count a target.
  const game = fixture()
  game.active = 'corp'
  const corp = decisionView(game, { phase: 'action', side: 'corp', options: basics(game, 'corp', []) })
  corp.turn++
  corp.run = { server: 'rd', phase: 'success', position: 0 }
  const other = decks['starter-runner'].cards
  assert.deepEqual(observation(corp, other, undefined, true, true, true, history),
    observation(corp, other, undefined, true, true, true))
  assert.deepEqual(observe('hq', 'approach-server')[0], [1, 0, 0])
  assert.deepEqual(observe('rd', 'success')[1], [1, 1, 0])
  assert.deepEqual(observe('hq', 'breach')[0], [2, 1, 0])
  assert.deepEqual(observe('archives', 'access')[2], [1, 1, 0])
  assert.deepEqual(observe()[2], [1, 1, 0])
  assert.deepEqual(observe('archives')[2], [2, 1, 0])
  v.turn++
  assert.deepEqual(observe('archives').slice(0, 3), [[0, 0, 0], [0, 0, 0], [1, 0, 0]])
})

test('Runner roots age only across consecutive action observations of the same projected handle', () => {
  const v = historyView(), history = new RunHistory(), list = decks['starter-corp'].cards
  const observe = () => observation(v, list, undefined, true, true, true, history)
  const age = () => observe().board.find(b => b[1] === 16)![17]
  const root = v.servers.find(s => s.root.length)!.root
  const a = root[0], b = { ...a, uid: 'fresh' }
  assert.equal(age(), 0)
  v.turn += 2
  v.phase = 'choice'
  root[0] = b
  assert.equal(age(), 0)
  root[0] = a
  assert.equal(age(), 2)
  v.phase = 'action'
  root[0] = b
  assert.equal(age(), 0)
  v.turn++
  root.push(a)
  v.successfulRun = true
  v.centralRuns = ['hq', 'archives']
  const row = observe(), previous = observation(v, list, undefined, true, true, true)
  assert.deepEqual(row.board.filter(r => r[1] === 16).map(r => r[17]), [1, 0])
  assert.deepEqual(row.state.slice(28, 32), [1, 1, 0, 1])
  row.state.fill(0, 28, 32)
  row.board.find(r => r[1] === 16)![17] = 0
  assert.deepEqual(row, previous)
  assert.throws(() => observation(v, list, undefined, true, true, false, history), /requires captions/)
})
