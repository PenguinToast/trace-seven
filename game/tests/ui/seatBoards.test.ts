import assert from 'node:assert/strict'
import test from 'node:test'
import type { Snapshot } from '../../protocol.ts'
import { receiveBoard } from '../../ui/seatBoards.ts'
import { fixture } from '../rulings/corpRulingsHelpers.ts'

function board(id: string, revision: number): Snapshot {
  return {
    brief: { id, revision, title: id, side: 'runner', branch: 0, at: 1, shared: false, share: false, rematch: false },
    view: fixture().frame().runner,
    undo: false,
  }
}

test('a deal or a late reply for a different seat cannot displace the open table', () => {
  const game = board('live', 5)
  const deal = board('next', 0)
  let boards = receiveBoard({}, 'live', game)
  boards = receiveBoard(boards, 'live', board('old', 2))
  boards = receiveBoard(boards, 'live', deal)
  assert.deepEqual(Object.keys(boards).sort(), ['live', 'next'])
  assert.equal(boards.live, game)
  assert.equal(boards.next, deal)
  boards = receiveBoard(boards, 'next', board('old', 3))
  assert.equal(boards.next, deal)
  assert.equal(boards.live, undefined)
})

test('stale replies and votes preserve the active view, but a private timing change takes effect', () => {
  const game = board('live', 4)
  const boards = { live: game }
  assert.equal(receiveBoard(boards, 'live', board('live', 3)), boards)
  const vote = board('live', 4)
  vote.brief.share = true
  const voted = receiveBoard(boards, 'live', vote)
  assert.equal(voted.live.view, game.view)
  assert.equal(voted.live.brief.share, true)
  const timing = board('live', 4)
  timing.view.manualFunding = !game.view.manualFunding
  assert.equal(receiveBoard(voted, 'live', timing).live.view, timing.view)
})

test('a private cancellation clears only the selected plan at the same revision', () => {
  const game = board('live', 4)
  game.view.nextAction = { key: 'next/draw', kind: 'draw', label: 'Draw 1 card' }
  game.view.turnPasses = ['corp', 'runner']
  const chat = structuredClone(game)
  const same = receiveBoard({ live: game }, 'live', chat)
  assert.equal(same.live.view, game.view)
  const cancel = structuredClone(chat)
  delete cancel.view.nextAction
  const cleared = receiveBoard(same, 'live', cancel)
  assert.equal(cleared.live.view.nextAction, undefined)
  assert.deepEqual(cleared.live.view.turnPasses, ['corp', 'runner'])
  const forget = structuredClone(cancel)
  forget.view.turnPasses = ['runner']
  assert.deepEqual(receiveBoard(cleared, 'live', forget).live.view.turnPasses, ['runner'])
})
