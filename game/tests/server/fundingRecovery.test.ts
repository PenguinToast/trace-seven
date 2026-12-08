import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match as Game } from '../../engine.ts'
import type { Allocation } from '../../engine/payments.ts'
import { playedMove } from '../../engine/playbackMove.ts'
import { archiveStep, expandArchive, readStored, verifyPosition } from '../../server/boardStorage.ts'
import type { Match } from '../../server/model.ts'
import { deal, restorePosition } from '../../server/recording.ts'
import type { Side } from '../../types.ts'

const table: Match = {
  id: 'funding', title: 'Two Mantles', seed: 'review', version: 'test', at: 0,
  head: 0, revision: 0, branch: 0, shares: [], votes: [], memory: {},
  seats: {
    corp: { owner: 'c', name: 'Corp', ready: true, deck: { ...decks['starter-corp'], cards: { tyr: 20 } } },
    runner: { owner: 'r', name: 'Runner', ready: true, deck: {
      ...decks['starter-runner'], cards: { mantle: 12, self_modifying_code: 8 },
    } },
  },
}

function act(game: Game, kind: string, print?: string) {
  const side = game.actingSeat
  const action = game.project(side).actions.find(a => a.kind === kind && (!print || a.id === print))
  assert.ok(action, kind)
  game.apply(side, action.key)
}

function activate(manual = true) {
  const game = deal(table)
  if (manual) game.apply('runner', 'funding')
  for (const kind of ['keep', 'keep', 'credit', 'credit', 'credit', 'end-turn', 'select']) act(game, kind)
  for (const id of ['mantle', 'mantle', 'self_modifying_code']) act(game, 'play', id)
  act(game, 'ability', 'self_modifying_code')
  return game
}

function pay(game: Game, amount: number) {
  const view = game.project('runner')
  const action = view.actions.find(a => a.kind === 'choice' && a.mode === amount)
  assert.ok(action)
  const move = playedMove(view, action.key, {}, 'runner', game.playbackMode('runner', action.key))
  game.apply('runner', action.key)
  return move
}

function save(game: Game) {
  return archiveStep({ frame: game.frame(false), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
}

test('a split payment keeps its original copies and open account across a change to active card order', t => {
  const game = activate()
  const [first, second] = game.rig
  const pool = game.runner.credits
  const opening = save(game)
  const before = game.project('runner').funding
  const forks = [0, 1].map(assigned => {
    const branch = restorePosition(opening.base, table)
    const move = pay(branch, assigned)
    const { bytes } = archiveStep({ frame: branch.frame(false), menu: branch.menu() }, move, 1, opening.base, branch)
    const row = readStored(bytes)
    const base = expandArchive(row, 1, opening.base)
    verifyPosition(base, row)
    return { assigned, base, offer: branch.project('runner').funding, menu: branch.menu() }
  })

  const original = Game.prototype.activeCards
  t.mock.method(Game.prototype, 'activeCards', function (this: Game, side?: Side) {
    return original.call(this, side).reverse()
  })
  const start = restorePosition(opening.base, table)
  assert.deepEqual(start.project('runner').funding, before)
  pay(start, 1)
  assert.deepEqual(start.project('runner').funding, forks[1].offer)

  for (const { assigned, base, offer, menu } of forks) {
    for (const amount of [1, 0]) {
      const restored = restorePosition(base, table)
      assert.deepEqual(restored.menu(), menu)
      assert.deepEqual(restored.project('runner').funding, offer)
      assert.equal(restored.project('corp').funding, undefined)
      const allocation = restored.decisionState().selection as Allocation
      assert.deepEqual(allocation.assigned, [{ source: restored.rig[0], used: assigned }])
      assert.deepEqual(allocation.remaining, [restored.rig[1], 'pool'])
      assert.equal(restored.runner.credits, pool)
      assert.deepEqual(restored.rig.slice(0, 2).map(p => p.counters.credit), [1, 1])
      pay(restored, amount)
      assert.equal(restored.runner.credits, pool - (2 - assigned - amount))
      assert.deepEqual(restored.rig.map(p => [p.uid, p.counters.credit]), [[first.uid, 1 - assigned], [second.uid, 1 - amount]])
      assert.equal(restored.runner.discard.filter(p => p.id === 'self_modifying_code').length, 1)
      assert.deepEqual(restored.decisionState().choice, { card: 'self_modifying_code', choose: 'install-card' })
    }
  }
})

test('missing, duplicate, ineligible and overcommitted funding sources fail before a debit', () => {
  const game = activate()
  pay(game, 0)
  const { base } = save(game)
  for (const fault of ['missing', 'duplicate', 'ineligible', 'order', 'overdraw', 'negative']) {
    const corrupt = structuredClone(base)
    const { assigned, remaining, payment } = corrupt.state.engine!.resolution.selection!
    switch (fault) {
      case 'missing': remaining.shift(); break
      case 'duplicate': remaining[0] = assigned[0].source; break
      case 'ineligible': remaining[0] = payment.target; break
      case 'order': remaining.reverse(); break
      case 'overdraw': assigned[0].used = 2; break
      case 'negative': assigned[0].used = -1; break
    }
    assert.throws(() => restorePosition(corrupt, table), /funding|outstanding payment/i, fault)
  }
  const { remaining } = game.decisionState().selection as Allocation
  remaining[0] = game.rig[0]
  assert.throws(() => save(game), /funding source/i)
})

test('automatic funding spends both Mantles before the pool without opening an allocation', () => {
  const game = activate(false)
  assert.equal(game.runner.credits, 3)
  assert.deepEqual(game.rig.map(p => p.counters.credit), [0, 0])
  assert.equal(game.runner.discard.filter(p => p.id === 'self_modifying_code').length, 1)
  assert.equal(game.decisionState().choice.choose, 'install-card')
})
