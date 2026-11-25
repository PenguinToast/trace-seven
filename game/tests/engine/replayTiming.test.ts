import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { decks } from '../../catalog.ts'
import { registry } from '../../registry.ts'
import type { ReplayInput } from '../../engine/replay.ts'
import type { Action, Side } from '../../types.ts'

type Step = { side: Side; input: ReplayInput }

function act(game: Match, match: string | ((a: Action) => boolean)): Step {
  const { side, actions } = game.project('omni')
  const action = actions.find((a) => (typeof match === 'string' ? a.kind === match : match(a)))
  assert.ok(action)
  return { side, input: game.record(side, action.key) }
}

function place(game: Match, id: string, server?: string) {
  const seat = server ? game.corp : game.runner
  const p = [...seat.hand, ...seat.deck].find((card) => card.id === id)!
  if (p.zone === 'deck') game.move(p, 'hand')
  assert.ok(game.install(p, server, Infinity).next().done)
  if (server) assert.ok(game.rez(p, Infinity).next().done)
}

function buffered(active: Side) {
  const game = new Match('replay timing', decks['starter-corp'], {
    ...decks['starter-runner'],
    cards: { buffer_drive: 1, sure_gamble: 10 },
  })
  game.active = active
  place(game, 'buffer_drive')
  game.move(game.runner.hand[0], 'discard')
  return game
}

test('Historic run passes and combined action menus survive Smart changes, then new plays use the new policy', () => {
  const before = registry.buffer_drive.smartStop
  try {
    for (const side of ['corp', 'runner'] as const) {
      registry.buffer_drive.smartStop = () => false
      const original = buffered(side)
      const past = [act(original, 'keep'), act(original, 'keep')]
      if (side === 'runner') past.push(act(original, (a) => a.kind === 'run' && a.server === 'rd'))
      const restored = buffered(side)
      registry.buffer_drive.smartStop = () => true
      for (const { side, input } of past) restored.resume(side, input)
      assert.deepEqual(restored.frame(), original.frame())
      act(restored, side === 'runner' ? 'continue' : 'credit')
      const d = restored.project('runner')
      assert.equal(d.window, side === 'runner' ? 'approach-server' : 'response')
      assert.ok(d.actions.some((a) => a.id === 'buffer_drive'))
      assert.ok(d.actions.every((a) => Object.getOwnPropertySymbols(a).length === 0))
    }
  } finally {
    registry.buffer_drive.smartStop = before
  }
})

test('A pending key keeps its original action even if the menu order changes', () => {
  const game = buffered('corp')
  const initial = game.menu()
  assert.throws(() => game.restoreMenu([initial[0], initial[0]]), /menu/)
  game.restoreMenu([...initial].reverse())
  assert.equal(game.project('corp').actions[0].kind, 'mulligan')
  const input = game.record('corp', '0.0')
  const restored = buffered('corp')
  restored.resume('corp', input)
  assert.deepEqual(restored.frame(), game.frame())
  assert.throws(() => game.record('runner', '0.0'), /stale/)
  const hold = game.record('runner', 'hold')
  restored.resume('runner', hold)
  assert.deepEqual(restored.frame(), game.frame())
})

test('An automatic Buffer Drive pick must recover the same copy from the heap on replay', () => {
  const game = buffered('runner')
  const opening = [act(game, 'keep'), act(game, 'keep')]
  const target = game.runner.discard[0]
  const recover = act(game, (a) => a.id === 'buffer_drive')
  assert.equal(game.runner.deck[0], target)

  const restored = buffered('runner')
  for (const { side, input } of opening) restored.resume(side, input)
  const substitute = restored.runner.hand[0]
  assert.equal(substitute.id, target.id)
  restored.move(restored.runner.discard[0], 'hand')
  restored.move(substitute, 'discard')
  assert.throws(() => restored.resume(recover.side, recover.input), /timing/)
  assert.equal(substitute.zone, 'discard')
})

test('A saved decline skips repeated Shackleton responses even if the new prompts have different wording', () => {
  function deal() {
    const g = new Match(
      'quick',
      { ...decks['starter-corp'], cards: { shackleton_grid: 1, pharos: 1, hedge_fund: 12 } },
      { ...decks['starter-runner'], cards: { cleaver: 1, overclock: 10 } },
    )
    g.active = 'runner'
    place(g, 'shackleton_grid', 'rd')
    place(g, 'pharos', 'rd')
    place(g, 'cleaver')
    return g
  }
  const g = deal()
  const past = [
    act(g, 'keep'),
    act(g, 'keep'),
    act(g, 'play'),
    act(g, (a) => a.label === 'R&D'),
    act(g, (a) => a.dynamic === 'auto-pump-and-break'),
    act(g, (a) => a.label === 'No'),
  ]
  const restored = deal()
  let asks = 0
  restored.yes = (side, msg, focus) => Match.prototype.yes.call(restored, side, msg + ' ' + ++asks, focus)
  for (const { side, input } of past) restored.resume(side, input)
  assert.ok(asks > 1)
  assert.ok(restored.run?.subs.every((s) => s.broken))
  assert.deepEqual(restored.frame(), g.frame())
})

test('Replay rejects missing or misaligned timing decisions', () => {
  const g = buffered('runner')
  const first = act(g, 'keep'),
    second = act(g, 'keep')
  assert.ok(second.input.route.length)
  for (const route of [second.input.route.slice(1), second.input.route.concat(second.input.route)]) {
    const restored = buffered('runner')
    restored.resume(first.side, first.input)
    assert.throws(() => restored.resume(second.side, { ...second.input, route }), /timing/)
  }
})
