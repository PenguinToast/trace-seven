import assert from 'node:assert/strict'
import test from 'node:test'
import { decks, validate } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { matchups } from '../neural/decks.ts'
import { gatewayPair, interventions, trace } from './oracle.ts'
import { COMPACT_PROFILE, compact } from './tensor.ts'

const starter = matchups('starter')[0]

test('Compact choices distinguish public alternatives without observing captions or keys', () => {
  const game = new Match('public-choice', ...starter, undefined, undefined, false, starter[0].format)
  const view = game.project(game.actingSeat)
  const list = starter[1].cards
  const actions = ['Stack', 'Heap', 'Grip'].map((label, i) => ({ kind: 'choice', label, key: String(i) }))
  const menu = { ...view, actions }
  const original = compact(menu, list)
  assert.deepEqual(original.actions.map(a => a[21]), [1, 2, 3])
  const renamed = actions.map((a, i) => ({ ...a, label: 'other ' + i, key: String(9 - i) }))
  assert.deepEqual(compact({ ...menu, actions: renamed }, list), original)
  const prior = compact(view, list, original.actions[1]).board.find(r => r[1] === 22)
  assert.equal(prior?.[17], 2)
  const semantic = actions.map((a, i) => ({ ...a, mode: ['draw', 'gain', 'decline'][i] }))
  const distinct = compact({ ...view, actions: semantic }, list).actions
  assert.deepEqual(distinct.map(a => a[21]), [0, 0, 0])
  assert.deepEqual(compact({ ...view, actions: semantic.reverse() }, list).actions, distinct.reverse())
})

test('Optional tensors keep the actual previous selection for each seat through forced passes', () => {
  const options = { seed: 'tensors', index: 1, mode: 'economy' as const, limit: 42 }
  const legacy = Array.from(trace(starter, options))
  const previous = new Map<string, number[]>()
  let forced = 0
  for (const e of trace(starter, { ...options, tensors: true })) {
    if (e.type === 'game') {
      assert.equal(e.tensors, true)
      assert.equal(e.tensorProfile, COMPACT_PROFILE)
      assert.ok(!('tensors' in legacy[0]))
      continue
    }
    if (e.type === 'end') break
    const expected = legacy[e.step + 1]
    assert.ok(expected.type === 'step' && !('tensor' in expected))
    assert.equal(e.choice, expected.choice)
    assert.deepEqual(e.chance, expected.chance)
    const t = e.tensor
    assert.ok(t)
    assert.equal(t.length, 52 + t[0] * 33 + t[1] * 36)
    assert.equal(t[1], e.actions.length)
    assert.equal(t[4], Number(e.side === 'runner'))
    const boardEnd = 52 + t[0] * 32
    const prior = previous.get(e.side)
    if (prior) {
      assert.deepEqual(t.slice(boardEnd - 32, boardEnd - 15), [prior[0], 22, 0,
        ...[1, 24, 25, 4, 5, 6, 11, 12, 13, 14, 15, 16, 22, 23].map(j => prior[j])])
      assert.equal(t[boardEnd - 15], prior[21])
    } else {
      for (let i = 53; i < boardEnd; i += 32) assert.notEqual(t[i], 22)
    }
    if (t[1] === 1 && e.actions[0].kind === 'continue') forced++
    previous.set(e.side, t.slice(boardEnd + 36 * e.choice, boardEnd + 36 * (e.choice + 1)))
  }
  assert.equal(previous.size, 2)
  assert.ok(forced > 0)
})

test('A branch changes only the requested decision and then follows the new legal history', () => {
  const options = { seed: 'branch', index: 0, mode: 'random' as const, limit: 5 }
  const original = Array.from(trace(starter, options))
  const at = original[2]
  assert.ok(at.type === 'step')
  const alt = interventions('branch/0', ['1=' + (1 - at.choice)])
  const events = Array.from(trace(starter, options, alt.policy))
  alt.finish()
  assert.deepEqual(events.slice(0, 2), original.slice(0, 2))
  assert.deepEqual(events[2], { ...at, choice: 1 - at.choice })
  assert.ok(events[3].type === 'step')
  assert.equal(events[3].chance.length, (1 - at.choice) * 29)
  assert.throws(() => interventions('branch/0', ['2=1', '2=1']))
  assert.throws(() => interventions('branch/0', ['3=0']).finish())
})

test('Gateway shards preserve the four registered matchups even with a shared Runner identity', () => {
  const pairs = [['built', 'conduit'], ['built', 'docklands'], ['mirror', 'conduit'], ['mirror', 'docklands']]
  for (const [index, [corp, runner]] of pairs.entries()) {
    const pair = gatewayPair(index)
    assert.deepEqual(pair, [decks[corp], decks[runner]])
    assert.deepEqual(gatewayPair(index + 28), pair)
    for (const deck of pair) {
      assert.equal(deck.format, 'system_gateway')
      assert.deepEqual(validate(deck), [])
    }
    const [header, opening] = trace(pair, { seed: 'gateway-a', index, mode: 'random', limit: 1 })
    assert.ok(header.type === 'game' && header.seed === 'gateway-a/' + index)
    assert.ok(opening.type === 'step')
    assert.equal(opening.state.corp.goal, 7)
    assert.equal(opening.state.runner.goal, 7)
  }
})

test('Economy traces cover both redraws, timing stops, mandatory draws and ordinary discard choices', () => {
  for (let index = 0; index < 4; index++) {
    const events = Array.from(trace(starter, { seed: 'basic', index, mode: 'economy', limit: 42 }))
    const steps = events.filter(e => e.type === 'step')
    const redraws = [[0, 0], [1, 1], [1, 0], [0, 1]][index]
    assert.deepEqual(steps.slice(0, 2).map(e => e.choice), redraws)
    assert.deepEqual(steps.slice(0, 7).map(e => e.phase),
      ['mulligan', 'mulligan', 'start-window', 'start-window', 'response', 'response', 'action'])
    assert.equal(steps[0].chance.length, 62)
    assert.equal(steps[1].chance.length, redraws[0] * 33)
    assert.equal(steps[2].chance.length, redraws[1] * 29)
    assert.equal(steps[2].state.corp.hand.length, 5)
    assert.equal(steps[4].state.corp.hand.length, 6)
    for (const side of ['corp', 'runner'] as const) {
      const own = steps.filter(e => e.side === side)
      const selected = own.map(e => e.actions[e.choice])
      assert.ok(selected.some(a => a.kind === 'draw'))
      assert.ok(selected.some(a => a.kind === 'credit'))
      assert.ok(selected.some(a => a.pickPurpose === 'discard'))
      assert.equal(own.find(e => e.phase === 'end-window' && e.state.active === side)?.state[side].hand.length, 5)
    }
    const end = events.at(-1)!
    assert.ok(end.type === 'end' && end.truncated && !end.winner)
  }
})

test('Replaying the action indices recreates the ordered piles and the acting view hides the other hand', () => {
  const options = { seed: 'rulings', index: 0, mode: 'random' as const, limit: 6000 }
  const pair = matchups('varied')[0]
  const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
  const game = new Match('rulings/0', ...pair, undefined, undefined, false, pair[0].format, timing)
  let completed = false
  for (const e of trace(pair, options)) {
    if (e.type === 'game') continue
    assert.equal(e.state.randomIndex, game['randomIndex'])
    for (const side of ['corp', 'runner'] as const) {
      assert.deepEqual(e.state[side].deck, game[side].deck.map(p => p.id))
      assert.deepEqual(e.state[side].hand, game[side].hand.map(p => p.id))
    }
    if (e.type === 'end') {
      assert.ok(e.winner)
      assert.equal(e.winner, game.winner)
      completed = true
      continue
    }
    assert.equal(e.side, game.actingSeat)
    const view = game.project(e.side)
    assert.deepEqual(e.actions.map(a => a.kind), view.actions.map(a => a.kind))
    assert.equal(e.view[e.side].deck, game[e.side].deck.length)
    const other = e.side === 'corp' ? 'runner' : 'corp'
    assert.deepEqual(e.view[other].hand, view[other].hand.map(p => p.id ?? null))
    assert.equal(e.view[other].deck, game[other].deck.length)
    if (e.step <= 1) assert.deepEqual(e.view[other].hand, Array(5).fill(null))
    game.apply(e.side, view.actions[e.choice].key)
  }
  assert.ok(completed)
})

test('Runs rotate through empty centrals once per turn, steal agendas and leave paid trash targets', () => {
  let paidTrash = 0
  for (const [index, pair] of matchups('starter').entries()) {
    const runs: string[] = []
    let archivesOrders = 0, steals = 0, completed = false
    for (const e of trace(pair, { seed: 'oracle', index, mode: 'runs', limit: 1500 })) {
      if (e.type === 'game') continue
      if (e.type === 'end') {
        assert.equal(e.winner, 'runner')
        assert.equal(e.winCondition, 'points')
        assert.equal(e.state.runner.scored.length, steals)
        completed = true
        continue
      }
      const action = e.actions[e.choice]
      assert.equal(e.state.rig.length, 0)
      assert.ok(e.state.servers.every(s => !s.ice.length && !s.root.length))
      if (e.phase === 'action' && e.side === 'runner') {
        if (e.state.runner.clicks === 4) {
          assert.equal(action.kind, 'run')
          assert.equal(e.state.turn, runs.length + 1)
          runs.push(action.server!)
        } else assert.ok(['credit', 'draw', 'end-turn'].includes(action.kind))
      }
      if (action.pickPurpose === 'access') {
        assert.equal(e.view.run?.server, 'archives')
        assert.equal(e.choice, 0)
        assert.ok(e.view.corp.discard.every(Boolean))
        archivesOrders++
      }
      if (e.phase !== 'access') continue
      if (e.view.run?.server === 'hq') {
        assert.equal(e.chance.length, 1)
        const [[size, selected]] = e.chance
        assert.equal(size, e.state.corp.hand.length)
        assert.equal(e.state.corp.hand[selected], e.view.accessing?.id)
      } else assert.deepEqual(e.chance, [])
      if (e.actions.some(a => a.access === 'trash' && a.creditCost)) paidTrash++
      if (e.actions.some(a => a.access === 'steal')) {
        assert.equal(action.access, 'steal')
        steals++
      } else assert.equal(action.access, 'leave')
    }
    assert.ok(completed && steals > 0 && archivesOrders > 0)
    assert.deepEqual(runs.slice(0, 3), ['hq', 'rd', 'archives'])
    for (let i = 3; i < runs.length; i++) assert.equal(runs[i], runs[i % 3])
  }
  assert.ok(paidTrash > 0)
})
