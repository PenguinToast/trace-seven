import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import type { Snapshot } from '../../protocol.ts'
import { matchOpponent, matchSummary } from '../../matchSearch.ts'
import { language } from '../../ui/i18n/translator.ts'
import { receiveBoard, rememberPrintings } from '../../ui/seatBoards.ts'

const samples = examples('seatBoards')

function board(id: string, revision: number): Snapshot {
  return {
    brief: { id, revision, title: id, side: 'runner', branch: 0, at: 1, shared: false, share: false, rematch: false },
    view: samples.frame('board/frame').runner,
    undo: false,
  }
}

test('the same name is a translated difficulty in solo play and a literal player name in a room', () => {
  const { t } = language('fr')
  const opponent = { name: 'Architect', account: false, share: false, rematch: false }
  const solo = { ...board('solo', 1).brief, opponent, level: 2 }
  const room = { ...solo, room: 'table' }
  assert.equal(matchSummary(solo, t).opponent, 'Architecte')
  assert.equal(matchSummary(solo).opponent, 'Architect')
  assert.equal(matchOpponent({ ...solo, runId: 'lessons' }, t), 'Adversaire')
  assert.equal(matchOpponent(room, t), 'Invité · Architect')
  assert.equal(matchOpponent({ ...room, opponent: { ...opponent, name: 'Guest' } }, t), 'Invité')
  assert.equal(matchOpponent({ ...room, opponent: { ...opponent, account: true } }, t), '@Architect')
})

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

test('reconnecting at the same decision replaces expired choices in the acting seat', () => {
  const old = board('live', 4)
  old.brief.side = 'corp'
  old.view = samples.frame('reconnecting-the-same-decision-replaces/frame').corp
  const incoming = { ...old, view: samples.frame('reconnecting-the-same-decision-replaces/incoming').corp }
  const { live } = receiveBoard({ live: old }, 'live', incoming)
  assert.equal(live.view, incoming.view)
  assert.notEqual(live.view.actions[0].key, old.view.actions[0].key)
})

test('a visibility correction reaches the waiting seat even when its choices are unchanged', () => {
  const ice = { uid: '86UT8AlWwvFZes', id: 'palisade', server: 'rd' }
  const incoming = { ...board('live', 4), view: samples.frame('visibility-correction-reaches-the-waiting/incoming').runner }
  const old = structuredClone(incoming)
  old.view.servers.flatMap(s => s.ice).find(f => f.uid === ice.uid)!.id = ice.id
  const { live } = receiveBoard({ live: old }, 'live', incoming)
  assert.equal(live.view, incoming.view)
  assert.ok(!live.view.servers.flatMap(s => s.ice).find(f => f.uid === ice.uid)!.id)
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

test('a brief reveal keeps its artwork only within the same branch and viewing permissions', () => {
  const before = { ...board('live', 2), printings: { hedge_fund: '01110' } }
  const after = { ...board('live', 3), printings: {} }
  assert.equal(receiveBoard({ live: before }, 'live', after).live.printings, before.printings)
  for (const changed of [
    { ...after, brief: { ...after.brief, branch: 1 } },
    { ...after, brief: { ...after.brief, id: 'rematch' } },
    { ...after, perspective: 'public' as const },
    { ...after, printings: undefined },
  ]) assert.equal(rememberPrintings(before, changed), changed)
  assert.equal(rememberPrintings({ ...before, opponentDecklist: { hedge_fund: 3 } }, after), after)
})
