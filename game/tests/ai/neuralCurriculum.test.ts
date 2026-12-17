import assert from 'node:assert/strict'
import test from 'node:test'
import { curriculum, openingHandicap, stages } from '../../bench/neural/curriculum.ts'
import { matchups } from '../../bench/neural/decks.ts'
import { encode } from '../../bench/neural/encode2.ts'
import { cards, deckCopies, validate } from '../../catalog.ts'
import { Match } from '../../engine.ts'

test('An opening handicap changes only the public Corp score while preserving both decks and deal streams', () => {
  for (const pool of ['starter', 'varied', 'standard'] as const) {
    const [corp, runner] = matchups(pool)[0]
    const make = () => new Match('opening-lead', corp, runner)
    const plain = make(), lead = make()
    assert.throws(() => openingHandicap(lead, lead.goal))
    openingHandicap(lead, 5)
    assert.throws(() => openingHandicap(lead, 1))
    for (let steps = 0; steps < 3; steps++) {
      for (const side of ['corp', 'runner'] as const) {
        const a = plain.project(side), b = lead.project(side)
        assert.equal(b.corp.points, a.corp.points + 5)
        assert.equal(b.corp.goal, a.corp.goal)
        assert.equal(b.runner.points, a.runner.points)
        assert.deepEqual(a.decklist, b.decklist)
        assert.deepEqual(a[side].hand, b[side].hand)
        assert.deepEqual(lead[side].deck.map(p => p.id), plain[side].deck.map(p => p.id))
      }
      if (steps === 2) break
      for (const game of [plain, lead]) {
        const actor = game.actingSeat
        const keep = game.project(actor).actions.find(a => a.kind === 'keep')
        assert.ok(keep)
        game.apply(actor, keep.key)
      }
    }
    assert.throws(() => openingHandicap(plain, 1))
  }
})

function start(stage: typeof stages[number]) {
  const index = stages.indexOf(stage)
  return curriculum('pilot/' + index, index, 'standard')
}

function move(g: Match, kind: string, server?: string) {
  const v = g.project(g.actingSeat)
  const a = v.actions.find(a => a.kind === kind && (!server || server === a.server))
  assert.ok(a, kind + ' missing at ' + v.phase)
  g.apply(v.side, a.key)
}

test('Curriculum conserves every physical copy in two complete legal registrations', () => {
  for (const pool of ['varied', 'standard'] as const) {
    for (let i = 0; i < stages.length * 3; i++) {
      const { game, corp, runner } = curriculum('inventory/' + i, i, pool)
      const zones = [
        ...game.servers.flatMap(s => [...s.ice, ...s.root]), ...game.rig,
        ...[game.corp, game.runner].flatMap(p => [...p.hand, ...p.deck, ...p.scored, ...p.discard, ...p.other]),
      ]
      assert.ok(!game.winner && game.project(game.actingSeat).actions.length > 1)
      for (const deck of [corp, runner]) {
        const v = game.project(deck.side)
        assert.deepEqual(validate(deck), [])
        assert.deepEqual(v.decklist, deck.cards)
        assert.equal(v[deck.side].goal, 7)
        const actual = zones.filter(p => p.owner === deck.side).map(p => p.id).sort()
        assert.deepEqual(actual, deckCopies(deck.cards))
      }
    }
  }
  for (const pool of ['swiss', 'dev', 'confirm', 'all', 'starter'])
    assert.throws(() => curriculum('inventory', 0, pool as 'standard'), /training pool/)
})

test('A seat cannot see private orders, rival hands or unrezzed guards', () => {
  for (const stage of ['defend', 'install'] as const) {
    const { game, corp, runner } = start(stage)
    const side = game.actingSeat, rival = side === 'corp' ? runner : corp
    const v = game.project(side)
    assert.ok(v[rival.side].hand.length)
    assert.ok(v[rival.side].hand.every(f => !f.id))
    assert.ok(!v.corp.deckOrder && !v.runner.deckOrder)
    if (stage === 'defend') {
      const remote = v.servers.find(s => s.id === 'remote1')!
      assert.equal(remote.root[0].id, undefined)
      assert.equal(remote.ice[0].id, undefined)
    }
    const before = encode(v, rival.cards, {})
    const opponent = game[rival.side]
    const i = opponent.deck.findIndex(p => p.id !== opponent.hand[0].id)
    assert.ok(i >= 0)
    const top = opponent.deck[i]
    opponent.deck[i] = opponent.hand[0]
    opponent.deck[i].zone = 'deck'
    opponent.hand[0] = top
    top.zone = 'hand'
    game.corp.deck.reverse()
    game.runner.deck.reverse()
    const list = Object.fromEntries(Object.entries(rival.cards).reverse())
    const after = game.project(side)
    after.decklist = Object.fromEntries(Object.entries(after.decklist!).reverse())
    assert.deepEqual(encode(after, list, {}), before)
  }
})

test('The Corp must take real credits, install and advance before scoring a seventh point', () => {
  for (const stage of ['score', 'advance', 'economy', 'build', 'install'] as const) {
    const { game } = start(stage)
    if (stage === 'economy') {
      assert.equal(game.corp.credits, 0)
      assert.ok(!game.project('corp').actions.some(a => a.kind === 'advance'))
      move(game, 'credit')
    }
    if (stage === 'install') {
      const v = game.project('corp')
      const install = v.actions.find(a => a.kind === 'play' && a.server === 'new' && cards[a.id!].advancement === 2)
      assert.ok(install)
      game.apply('corp', install.key)
    }
    const advances = stage === 'score' ? 0 : stage === 'build' || stage === 'install' ? 2 : 1
    for (let i = 0; i < advances; i++) {
      assert.ok(!game.project('corp').actions.some(a => a.kind === 'score'))
      move(game, 'advance')
    }
    assert.equal(game.winner, undefined)
    move(game, 'score')
    assert.equal(game.winner, 'corp')
    assert.equal(game.winCondition, 'points')
  }
})

test('Missing the last advance allows a steal on the next turn', () => {
  const { game } = start('advance')
  move(game, 'credit')
  move(game, 'end-turn')
  move(game, 'run', 'remote1')
  move(game, 'continue')
  move(game, 'continue')
  move(game, 'choice')
  assert.equal(game.winner, 'runner')
  assert.equal(game.winCondition, 'points')
})

test('Rezzing the guard changes the winner of the same deal', () => {
  for (const defend of [true, false]) {
    const { game } = start('defend')
    move(game, 'run', 'remote1')
    assert.equal(game.actingSeat, 'corp')
    if (defend) {
      move(game, 'rez')
      move(game, 'continue')
      move(game, 'end-turn')
      move(game, 'continue')
      move(game, 'advance')
      move(game, 'score')
    } else {
      move(game, 'continue')
      move(game, 'continue')
      move(game, 'continue')
      move(game, 'choice')
    }
    assert.equal(game.winner, defend ? 'corp' : 'runner')
    assert.equal(game.winCondition, 'points')
  }
})
