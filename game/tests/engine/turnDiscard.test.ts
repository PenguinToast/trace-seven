import test from 'node:test'
import assert from 'node:assert/strict'
import { InvalidDiscard } from '../../engine/turnDiscard.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { start } from '../puzzles/play.ts'
import type { Puzzle } from '../../puzzles/types.ts'

function turn(p: Partial<Puzzle> = {}) {
  const base = findPuzzle('cover-charge')!
  return start({
    ...base, side: 'corp', clicks: 0, servers: [],
    corp: { ...base.corp, identity: 'weyland_consortium_built_to_last', hand: ['palisade', 'hedge_fund', 'palisade', 'offworld_office', 'hedge_fund', 'hedge_fund', 'palisade'] },
    runner: { ...base.runner, hand: ['cleaver', 'sure_gamble', 'overclock', 'cleaver', 'overclock', 'sure_gamble', 'cleaver'] },
    ...p,
  }, true)
}

for (const side of ['corp', 'runner'] as const) {
  test(side + ' turn end records exact copies, preserves discard order and rejects partial or invalid picks', () => {
    const game = turn({ side })
    const before = game.project(side)
    const hand = before[side].hand
    const a = before.actions.find(a => a.kind === 'end-turn')!
    assert.equal(a.discardCount, 2)
    const ids = [hand[6].uid, hand[1].uid]
    for (const discards of [[], [ids[0]], [ids[0], ids[0]], [ids[0], 'missing'], [...ids, hand[0].uid]]) {
      assert.throws(() => game.apply(side, a.key, { discards }), InvalidDiscard)
      assert.deepEqual(game.project(side), before)
    }
    game.apply(side, a.key, { discards: ids })
    assert.deepEqual(game[side].hand.map(f => f.uid), hand.filter(f => !ids.includes(f.uid)).map(f => f.uid))
    assert.deepEqual(game[side].discard.map(f => f.id), [hand[6].id, hand[1].id])
    assert.ok(game[side].discard.every(f => f.faceup === (side === 'runner')))
    for (const viewer of ['corp', 'runner', 'spectator', 'omni'] as const) {
      const moves = game.project(viewer).events!.filter(e => e.kind === 'transfer')
        .filter(e => e.from === 'hand' && e.destination === 'discard')
      assert.deepEqual(moves.map(e => e.handUid), viewer === side || viewer === 'omni' ? ids : [undefined, undefined])
      assert.deepEqual(moves.map(e => e.id), side === 'runner' ? [hand[6].id, hand[1].id] : [undefined, undefined])
    }
  })
}

test('after an action-end install, discard uses the remaining hand', () => {
  const game = turn({ servers: [{ id: 'hq', root: [{ id: 'mercia_b4ll4rd', rezzed: true }] }] })
  const actions = () => game.project('corp').actions
  const end = actions().find(a => a.kind === 'end-turn')!
  assert.equal(end.discardCount, undefined)
  assert.throws(() => game.apply('corp', end.key, { discards: game.corp.hand.slice(0, 2).map(f => f.uid) }), InvalidDiscard)
  game.apply('corp', end.key)
  game.apply('corp', actions().find(a => a.id === 'palisade')!.key)
  game.apply('corp', actions().find(a => a.server === 'hq')!.key)
  const pick = actions().find(a => a.id === 'offworld_office')!
  assert.equal(pick.discardCount, 1)
  game.apply('corp', pick.key, { discards: [pick.card!] })
  assert.equal(game.corp.hand.length, 5)
  assert.deepEqual(game.corp.discard.map(p => p.id), ['offworld_office'])
})

test('a partially recorded discard locks earlier choices and commits together at the modified hand limit', () => {
  const game = turn({ side: 'runner' })
  const actions = () => game.project('runner').actions
  game.runner.core = 1
  game.apply('runner', actions().find(a => a.kind === 'end-turn')!.key)
  const first = actions()[0]
  game.apply('runner', first.key)
  const next = actions()[2]
  assert.equal(next.discardCount, 2)
  assert.equal(game.runner.discard.length, 0)
  assert.ok(!game.project('corp').events?.some(e => e.kind === 'transfer' && e.destination === 'discard'))
  assert.throws(() => game.apply('runner', next.key, { discards: [next.card!, first.card!] }), InvalidDiscard)
  assert.throws(() => game.apply('runner', next.key, { discards: [actions()[0].card!, next.card!] }), InvalidDiscard)
  const ids = [next.card!, actions()[0].card!]
  game.apply('runner', next.key, { discards: ids })
  assert.deepEqual(game.runner.discard.map(c => c.uid), [first.card, ...ids])
  assert.equal(game.runner.hand.length, 4)
})

test('confirming the discards leaves the post-discard draw window open', () => {
  const game = turn({
    side: 'runner', rig: ['stoneship_chart_room'],
    runner: { ...findPuzzle('cover-charge')!.runner, hand: Array(6).fill('cleaver'), deck: ['sure_gamble', 'overclock'] },
  })
  const end = game.project('runner').actions.find(a => a.kind === 'end-turn')!
  game.apply('runner', end.key, { discards: [game.runner.hand[0].uid] })
  const v = game.project('runner')
  assert.equal(v.window, 'end-window')
  assert.equal(v.runner.hand.length, 5)
  game.apply('runner', v.actions.find(a => a.id === 'stoneship_chart_room')!.key)
  assert.equal(game.runner.hand.length, 7)
})
