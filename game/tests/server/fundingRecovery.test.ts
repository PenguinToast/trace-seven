import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match as Game } from '../../engine.ts'
import type { Allocation } from '../../engine/payments.ts'
import { moveMessage, playedMove, validPlaybackMove } from '../../engine/playbackMove.ts'
import { english } from '../../engine/messages.ts'
import { InvalidPick } from '../../engine/errors.ts'
import { archiveStep, expandArchive, offerFingerprint, readStored, verifyPosition } from '../../server/boardStorage.ts'
import type { Match } from '../../server/model.ts'
import { deal, restoreGame, restoreOffer, restorePosition } from '../../server/recording.ts'
import type { Side } from '../../types.ts'
import { recommend } from '../../ai.ts'
import { install, live } from '../rulings/corpRulingsHelpers.ts'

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

function runnerTurn(table: Match, manual: boolean) {
  const game = deal(table)
  if (manual) game.apply('runner', 'funding')
  for (const kind of ['keep', 'keep', 'credit', 'credit', 'credit', 'end-turn', 'select']) act(game, kind)
  return game
}

function setup(table: Match, manual = true) {
  const game = runnerTurn(table, manual)
  for (const id of ['mantle', 'mantle', 'self_modifying_code']) act(game, 'play', id)
  return game
}

function activate(manual = true) {
  const game = setup(table, manual)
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

function resume(game: Game) {
  const start = { rev: 0, parent: -1, side: game.actingSeat, frame: save(game).bytes }
  const restored = restoreGame(table, [start]).game
  assert.deepEqual(restored.menu(), game.menu())
  return restored
}

test('one payment can skip a specific copy and debit another and the pool after a cold resume', () => {
  for (const partial of [false, true]) {
    const opening = activate()
    if (partial) pay(opening, 0)
    const saved = save(opening)
    const game = restorePosition(saved.base, table)
    const before = game.project('runner')
    const [first, second] = game.rig
    const fundingPlan = [{ source: second.uid, amount: 1 }, { source: 'pool', amount: 1 }]
    if (!partial) fundingPlan.unshift({ source: first.uid, amount: 0 })
    const key = before.actions.find(a => a.mode === fundingPlan[0].amount)!.key
    const move = playedMove(before, key, { fundingPlan })
    fundingPlan.reverse()
    assert.deepEqual(playedMove(before, key, { fundingPlan }), move)
    assert.ok(validPlaybackMove(move))
    assert.equal(english(moveMessage(move)), '1₡ from Mantle · 1₡ from Credit pool')
    game.apply('runner', key, { fundingPlan })
    assert.deepEqual([first.counters.credit, second.counters.credit, game.runner.credits], [1, 0, before.runner.credits - 1])
    assert.equal(game.decisionState().choice.choose, 'install-card')
    const recorded = archiveStep({ frame: game.frame(false), menu: game.menu() }, move, 1, saved.base, game)
    const row = readStored(recorded.bytes)
    assert.equal(row.playback.kind, 'pay')
    assert.deepEqual(restoreOffer(expandArchive(row, 1, saved.base), table, row).menu(), game.menu())
  }
})

test('reordering offered amounts and source previews preserves the original payment choice', t => {
  const game = activate()
  const view = game.project('runner')
  const zero = view.actions.find(a => a.mode === 0)!
  const row = readStored(save(game).bytes)
  const displayed = structuredClone(view)
  displayed.funding!.sources.reverse()
  assert.equal(offerFingerprint(displayed, game.menu()), row.offer)
  const original = Game.prototype.choiceMenu
  t.mock.method(Game.prototype, 'choiceMenu', function (this: Game, ...args: Parameters<typeof original>) {
    const menu = original.apply(this, args)
    if (menu.funding) menu.options.reverse()
    return menu
  })
  const restored = restoreOffer(expandArchive(row, 0), table, row)
  assert.equal(restored.reissuedMenu, false)
  restored.apply('runner', zero.key)
  assert.equal(restored.project('runner').funding!.sources[0].assigned, 0)
})

test('invalid splits and stale or unauthorized offers leave the payment decision and all balances intact', () => {
  const game = activate()
  pay(game, 1)
  const before = game.frame()
  const key = game.project('runner').actions.find(a => a.mode === 0)!.key
  const [first, second] = game.rig
  const skip = { source: second.uid, amount: 0 }
  const pool = { source: 'pool', amount: 1 }
  const fundingPlan = [skip, pool]
  for (const entries of [
    [], [pool], [skip, skip], [skip, { ...pool, source: 'run' }],
    [{ ...skip, source: first.uid }, pool], [{ source: first.uid, amount: 1 }, skip, pool],
    [{ ...skip, amount: 1 }, { ...pool, amount: 0 }],
    ...[-1, 0, 0.5, 2, NaN].map(amount => [skip, { ...pool, amount }]),
  ]) assert.throws(() => game.apply('runner', key, { fundingPlan: entries }), InvalidPick)
  assert.throws(() => game.apply('corp', key, { fundingPlan }), InvalidPick)
  assert.throws(() => game.apply('runner', 'funding', { fundingPlan }), InvalidPick)
  assert.throws(() => game.apply('runner', key, { fundingPlan, pickKeys: [key] }), InvalidPick)
  second.counters.credit++
  assert.throws(() => game.apply('runner', key, { fundingPlan }), InvalidPick)
  second.counters.credit--
  assert.deepEqual(game.frame(), before)
  game.apply('runner', key, { fundingPlan })
  assert.deepEqual([first.counters.credit, second.counters.credit], [0, 1])
  assert.throws(() => game.apply('runner', key, { fundingPlan }), InvalidPick)
})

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

test('outside a run automatic funding spends recurring Mantles before the pool', () => {
  const game = activate(false)
  assert.equal(game.runner.credits, 3)
  assert.deepEqual(game.rig.map(p => p.counters.credit), [0, 0])
  assert.equal(game.runner.discard.filter(p => p.id === 'self_modifying_code').length, 1)
  assert.equal(game.decisionState().choice.choose, 'install-card')
})

test('Stop at all windows reviews the first install from a resumed action menu', () => {
  const game = runnerTurn(table, false)
  const paladin = install(game, 'paladin_poemu')
  paladin.counters.credit = 1
  game.timingVersion = 8
  game.apply('runner', 'windows')
  act(game, 'continue')
  const restored = resume(game)
  act(restored, 'play', 'mantle')
  assert.deepEqual(restored.project('runner').funding?.sources.map(s => s.uid ?? s.kind), [paladin.uid, 'pool'])
  pay(restored, 0)
  assert.deepEqual(restored.rig.map(p => p.id), ['paladin_poemu', 'mantle'])
  assert.equal(restored.rig[0].counters.credit, 1)
  assert.equal(restored.runner.credits, game.runner.credits - 1)
})

test('Stop at all windows reviews a new ability in a resumed window but preserves a search already in progress', () => {
  const game = setup(table, false)
  install(game, 'paladin_poemu').counters.credit = 1
  game.timingVersion = 8
  game.apply('runner', 'windows')
  const restored = resume(game)
  act(restored, 'ability', 'self_modifying_code')
  assert.equal(restored.project('runner').funding?.cost, 2)
  pay(restored, 0)
  pay(restored, 0)
  assert.equal(restored.runner.credits, game.runner.credits - 2)

  // If the ability was already paid for, finish its install under the old rules.
  act(game, 'ability', 'self_modifying_code')
  const search = resume(game)
  act(search, 'select', 'mantle')
  const memory = resume(search)
  assert.equal(memory.decisionState().choice.choose, 'trash-for-memory')
  act(memory, 'choice')
  assert.deepEqual(memory.rig.map(p => p.counters.credit), [0, 0, 0, 1])
  assert.equal(memory.runner.credits, game.runner.credits)
})

test('upgrading a live match preserves the advice and first assignment of an unfinished split', () => {
  const game = setup(table)
  game.timingVersion = 6
  act(game, 'run')
  game.apply('runner', 'hold')
  act(game, 'continue')
  act(game, 'ability', 'self_modifying_code')
  pay(game, 0)
  const before = game.project('runner').funding!
  assert.deepEqual(before.sources.map(s => s.assigned ?? s.suggested), [0, 0, 2])
  const restored = resume(game)
  assert.deepEqual(restored.project('runner').funding, before)
  pay(restored, 1)
  assert.deepEqual(restored.rig.map(p => p.counters.credit), [1, 0])
  assert.equal(restored.runner.credits, 2)
})

test('a mid-run search offers to save stealth before the breaker is installed and each split survives a cold resume', () => {
  const match = structuredClone(table)
  match.seed = 'search'
  match.seats.runner.deck!.cards.afterimage = 1
  const game = setup(match, false)
  game.move(game.rig[1], 'discard')
  const console = install(game, 'methuselah')
  console.counters.credit = 2
  assert(game.runner.deck.some(p => p.id === 'afterimage'))
  game.runner.credits = 8
  act(game, 'run')
  game.apply('runner', 'hold')
  act(game, 'continue')
  act(game, 'ability', 'self_modifying_code')
  const search = game.project('runner')
  assert.deepEqual(search.funding!.sources.map(s => s.suggested), [0, 0, 2])
  pay(game, 0)
  pay(game, 0)
  assert.equal(game.runner.credits, 6)
  act(game, 'select', 'afterimage')
  const choice = game.project('runner')
  assert.equal(choice.funding?.sources[0].suggested, 0)
  assert.equal(choice.funding?.cost, 4)
  assert.deepEqual(choice.funding?.sources.map(s => s.uid ?? s.kind), [console.uid, 'pool'])
  assert.equal(recommend(choice)?.action.mode, 0)
  assert.equal(game.project('corp').funding, undefined)
  const opening = readStored(save(game).bytes)
  for (const spend of [0, 1, 2]) {
    const restored = restoreOffer(expandArchive(opening, 0), match, opening)
    assert.deepEqual(restored.project('runner').funding, choice.funding)
    pay(restored, spend)
    const paid = readStored(save(restored).bytes)
    const next = restoreOffer(expandArchive(paid, 0), match, paid)
    const breaker = next.rig.find(p => p.id === 'afterimage')!
    assert.ok(breaker)
    assert.equal(next.runner.credits, 2 + spend)
    assert.equal(next.money('runner', 'stealth', breaker), 3 - spend)
  }
})

test('GameNET cannot collect for the Runner’s own split payment during an HQ run', () => {
  const corp = table.seats.corp
  const match: Match = { ...table, seats: {
    ...table.seats, corp: { ...corp, deck: { ...corp.deck!, identity: 'gamenet_where_dreams_are_real' } },
  } }
  const game = setup(match)
  act(game, 'run')
  assert.equal(game.run?.server, 'hq')
  game.apply('runner', 'hold')
  act(game, 'continue')
  act(game, 'ability', 'self_modifying_code')
  pay(game, 1)
  assert.equal(game.corp.credits, 8)
  const { base, bytes } = save(game)
  const row = readStored(bytes)
  const payment = base.state.engine!.resolution.selection!.payment
  assert.deepEqual(Object.keys(payment).sort(), ['amount', 'purpose', 'side', 'target'])
  for (const flag of [{ causedBy: 'corp' }, { stealFee: true }]) {
    const broken = restoreOffer(base, match, row)
    Object.assign((broken.decisionState().selection as Allocation).payment, flag)
    assert.throws(() => save(broken), /progress for \/funding-source/)
    const invalid = structuredClone(base)
    Object.assign(invalid.state.engine!.resolution.selection!.payment, flag)
    assert.throws(() => restorePosition(invalid, match), /progress for \/funding-source/)
  }
  for (const amount of [0, 1]) {
    const restored = restoreOffer(base, match, row)
    const move = pay(restored, amount)
    const next = archiveStep({ frame: restored.frame(false), menu: restored.menu() }, move, 1, base, restored)
    const stored = readStored(next.bytes)
    const search = restoreOffer(expandArchive(stored, 1, base), match, stored)
    assert.equal(search.corp.credits, 8)
    assert.equal(search.runner.credits, 2 + amount)
    assert.equal(search.runner.discard.filter(p => p.id === 'self_modifying_code').length, 1)
    assert.equal(search.decisionState().choice.choose, 'install-card')
  }
})

test('Heinlein waits for the split Thule payment across recovery', () => {
  const corp = table.seats.corp
  const match: Match = { ...table, seats: {
    ...table.seats, corp: { ...corp, deck: { ...corp.deck!, identity: 'thule_subsea_safety_below', cards: { greenmail: 20 } } },
  } }
  const game = runnerTurn(match, true)
  live(game, 'heinlein_grid', 'hq')
  game.corp.badPub = 1
  act(game, 'run')
  act(game, 'continue')
  // Access the root, leave the grid, steal from HQ and pay Thule.
  for (let i = 0; i < 4; i++) act(game, 'choice')
  assert.equal(game.project('runner').funding?.cost, 2)
  const { base, bytes } = save(game)
  const restored = restoreOffer(base, match, readStored(bytes))
  for (const g of [game, restored]) {
    assert.equal(g.runner.clicks, 3)
    pay(g, 1)
    assert.equal(g.runner.clicks, 2)
    assert.equal(g.runner.credits, 0)
    assert.equal(g.runner.core, 0)
  }
  assert.deepEqual(game.project('runner').events, restored.project('runner').events)
})
