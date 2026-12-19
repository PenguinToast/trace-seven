import test from 'node:test'
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { english } from '../../engine/messages.ts'
import { boardMoveKey } from '../../protocol.ts'
import { bundlePlan } from '../../puzzles/bundle.ts'
import { puzzleOptions } from '../../puzzles/moves.ts'
import { puzzleSelection, replyOption } from '../../puzzles/recording.ts'
import { sample } from '../../puzzles/starters.ts'
import { matchStore } from '../../server/matchStore.ts'
import { puzzleAuthorPlay } from '../../server/puzzleAuthorPlay.ts'
import type { View } from '../../types.ts'
import { localServer, peerSeat, session } from './testServer.ts'

const discard = ['hedge_fund', 'hedge_fund', 'ice_wall']
function picks(v: View, count = 2) {
  const copies = v.actions.filter(a => a.archives && a.id === 'hedge_fund')
  assert.equal(copies.length, count)
  assert.ok(v.archivesQuote)
  return {
    quote: v.archivesQuote,
    picks: [{ key: copies[0].key }, { key: copies[1].key, source: v.rig.find(c => c.id === 'cupellation')!.uid }],
  }
}

test('Archives quick picks record each choice, recover the hosted copy and rewind to fresh keys', async t => {
  const { peer, restart, db } = await localServer(t)
  let player = await peer('runner')
  const store = matchStore(db)
  const match = await store.create(
    {
      corp: {
        name: 'Corp',
        owner: 'AI',
        ready: true,
        deck: {
          ...decks['starter-corp'],
          cards: { ...decks['starter-corp'].cards, hedge_fund: 3, ice_wall: 1 },
        },
      },
      runner: {
        ...peerSeat(player.token),
        deck: {
          ...decks['starter-runner'],
          cards: { ...decks['starter-runner'].cards, cupellation: 1 },
        },
      },
    },
    'Archives',
    {
      seed: 'archives-quick',
      level: 2,
      setup: {
        corp: { discard, hand: ['hedge_fund'] },
        rig: ['cupellation'],
      },
    },
  )
  for (let step = 0; step < 14; step++) {
    const { frame } = await store.head(match)
    const v = frame[frame.runner.decision]
    if (v.actions.some(a => a.archives)) break
    const action =
      v.actions.find(
        a =>
          a.kind === 'keep' ||
          (a.kind === 'play' && a.id === 'hedge_fund') ||
          (a.kind === 'run' && a.server === 'archives'),
      ) ??
      v.actions.find(a => a.kind === 'credit') ??
      v.actions.find(a => a.kind === 'continue' || a.kind === 'end-turn')
    assert.ok(action, v.phase)
    await store.move(match, v.side, action.key)
  }
  const game = session(match.id)
  const watch = () => game.watch(player)
  const start = await watch(),
    archives = picks(start.view, 3)
  const target = start.view.actions.find(a => a.key === archives.picks[1].key)!.card
  const order = { ...game.stamp(start), key: boardMoveKey(archives.picks[0].key, { archives }), archives }
  await assert.rejects(player.send('move', { ...order, key: archives.picks[0].key }))
  await assert.rejects(
    player.send('move', { ...order, archives: { ...archives, picks: [archives.picks[0], archives.picks[0]] } }),
  )
  await assert.rejects(
    player.send('move', {
      ...order,
      archives: { ...archives, picks: [archives.picks[0], { ...archives.picks[1], source: target }] },
    }),
  )
  assert.equal((await watch()).step, start.step)
  await player.send('move', order)
  await restart()
  player = await peer('runner')
  const done = await watch()
  assert.ok(done.step !== undefined && start.step !== undefined)
  assert.ok(done.step >= start.step + 3)
  assert.equal(done.view.rig.find(c => c.id === 'cupellation')!.hosted![0].uid, target)
  assert.equal(done.view.runner.credits, start.view.runner.credits - 1)
  await game.move(player, 'concede')
  const replay = (perspective: string) => player.send('replay', { match: match.id, perspective })
  assert.match((await replay('runner')).decisions.slice(start.step + 1, done.step + 1).join(' '), /Cupellation/)
  assert.deepEqual(
    new Set((await replay('corp')).decisions.slice(start.step + 1, done.step + 1)),
    new Set(['runner decision']),
  )
  await player.send('rewind', { ...game.stamp(await watch()), to: start.step })
  const fresh = await watch(),
    again = picks(fresh.view, 3)
  const key = boardMoveKey(again.picks[0].key, { archives: again })
  await assert.rejects(
    player.send('move', {
      ...game.stamp(fresh),
      key,
      archives: { ...again, picks: [again.picks[0], archives.picks[1]] },
    }),
  )
  await assert.rejects(
    player.send('move', { ...game.stamp(fresh), key, archives: { ...again, quote: archives.quote } }),
  )
  await player.send('move', { ...game.stamp(fresh), key, archives: again })
  assert.equal((await watch()).view.runner.credits, done.view.runner.credits)
})

test('Authored Archives picks preserve copy and cost across seeds and record only actual solver moves', () => {
  const puzzle = sample('runner', s => s)
  puzzle.corp.discard = discard
  puzzle.rig = ['cupellation']
  puzzle.runner.credits = 10
  const mode = 'record'
  let start = puzzleAuthorPlay({ puzzle, mode, moves: [{ kind: 'run', actor: 'runner', server: 'archives' }] })
  if (!start.view.actions.some(a => a.archives))
    start = puzzleAuthorPlay({
      puzzle,
      mode,
      moves: start.moves,
      action: { key: start.view.actions.find(a => a.kind === 'continue')!.key },
    })
  const v = start.view,
    archives = picks(v),
    key = archives.picks[0].key
  const options = puzzleOptions(v).map(({ action, move }) => ({ key: action.key, move }))
  const reply = puzzleSelection(v, key, { archives }, options)!
  assert.ok(reply.bundle && 'archives' in reply.bundle)
  assert.match(english(replyOption(reply, v, key).caption), /Hedge Fund #1.*Cupellation.*Hedge Fund #2.*1 credit/)
  const other = puzzleAuthorPlay({ puzzle: { ...puzzle, id: 'other-seed' }, mode, moves: start.moves }).view
  const expected = picks(other),
    first = other.actions.find(a => a.key === expected.picks[0].key)!
  assert.deepEqual(bundlePlan(other, first, reply.bundle, puzzleOptions(other)), { archives: expected })
  reply.bundle.archives[0].source = reply.bundle.archives[1].source
  assert.equal(bundlePlan(other, first, reply.bundle, puzzleOptions(other)), undefined)
  delete reply.bundle.archives[0].source
  reply.bundle.archives[1].tools[0].price = 0
  assert.equal(bundlePlan(other, first, reply.bundle, puzzleOptions(other)), undefined)
  const done = puzzleAuthorPlay({ puzzle, mode, moves: start.moves, action: { key, plan: { archives } } })
  assert.ok(done.moves.length >= start.moves.length + 3)
  assert.ok(done.moves.every(m => !m.bundle || !('archives' in m.bundle)))
  const resumed = puzzleAuthorPlay({ puzzle, mode, moves: done.moves })
  assert.equal(resumed.validCount, done.moves.length)
  assert.equal(resumed.view.runner.credits, 9)
  assert.equal(
    resumed.view.rig.find(c => c.id === 'cupellation')!.hosted![0].uid,
    v.actions.find(a => a.key === archives.picks[1].key)!.card,
  )
})
