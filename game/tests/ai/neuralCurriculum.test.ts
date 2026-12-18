import assert from 'node:assert/strict'
import test from 'node:test'
import { breakerLesson, curriculum, openingHandicap, stages } from '../../bench/neural/curriculum.ts'
import { matchups } from '../../bench/neural/decks.ts'
import { encode } from '../../bench/neural/encode2.ts'
import { cards, deckCopies, validate, type Deck } from '../../catalog.ts'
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

function inventory(game: Match, corp: Deck, runner: Deck) {
  const zones = [
    ...game.servers.flatMap(s => [...s.ice, ...s.root]), ...game.rig,
    ...[game.corp, game.runner].flatMap(p => [...p.hand, ...p.deck, ...p.scored, ...p.discard, ...p.other]),
  ]
  assert.equal(new Set(zones.map(p => p.uid)).size, zones.length)
  for (const deck of [corp, runner]) {
    const v = game.project(deck.side)
    assert.deepEqual(validate(deck), [])
    assert.deepEqual(v.decklist, deck.cards)
    assert.equal(v[deck.side].goal, 7)
    const actual = zones.filter(p => p.owner === deck.side).map(p => p.id).sort()
    assert.deepEqual(actual, deckCopies(deck.cards))
  }
}

test('Curriculum conserves every physical copy in two complete legal registrations', () => {
  for (const pool of ['varied', 'standard'] as const) {
    for (let i = 0; i < stages.length * 3; i++) {
      const { game, corp, runner } = curriculum('inventory/' + i, i, pool)
      inventory(game, corp, runner)
      assert.ok(!game.winner && game.project(game.actingSeat).actions.length > 1)
    }
  }
  for (const pool of ['swiss', 'dev', 'confirm', 'all', 'starter'])
    assert.throws(() => curriculum('inventory', 0, pool as 'standard'), /training pool/)
})

test('Breaker diagnostics keep both registrations and hidden orders fixed across interventions', () => {
  assert.throws(() => breakerLesson('invalid', 0, 'dev' as 'standard', 'grip'), /training pool/)
  for (const pool of ['standard', 'varied'] as const) {
    for (let i = 0; i < 16; i++) {
      const deal = 'lesson/' + i
      const { game: base, guard, breaker, corp, runner } = breakerLesson(deal, i, pool, 'grip')
      const ids = (pieces: { id: string }[]) => pieces.map(p => p.id)
      for (const variant of ['grip', 'installed', 'open'] as const) {
        const start = breakerLesson(deal, i, pool, variant, false, true)
        const g = start.game, installed = variant === 'installed', open = variant === 'open'
        assert.deepEqual([start.guard, start.breaker, start.corp, start.runner], [guard, breaker, corp, runner])
        inventory(g, corp, runner)
        assert.equal(g.turn, base.turn)
        for (const side of ['corp', 'runner'] as const) {
          for (const zone of ['deck', 'scored', 'discard'] as const)
            assert.deepEqual(ids(g[side][zone]), ids(base[side][zone]))
          assert.ok(g.project(side)[side === 'corp' ? 'runner' : 'corp'].hand.every(p => !p.id))
        }
        const grip = ids(base.runner.hand)
        assert.ok(grip.includes(breaker))
        if (installed) grip.splice(grip.indexOf(breaker), 1)
        assert.deepEqual(ids(g.runner.hand), grip)
        assert.deepEqual(ids(g.corp.hand), [...ids(base.corp.hand), ...open ? [guard] : []])
        assert.deepEqual(ids(g.rig), installed ? [breaker] : [])
        assert.equal(g.runner.credits, base.runner.credits - (installed ? cards[breaker].cost! : 0))
        assert.equal(g.runner.clicks, installed ? 2 : 3)
        const view = g.project('runner')
        const remote = view.servers.find(s => s.id === 'remote1')!
        assert.ok(view.actions.length > 1 && remote.root[0].counters!.advancement! > 0)
        assert.equal(remote.root[0].id, undefined)
        assert.deepEqual(remote.ice.map(f => f.id), open ? [] : [guard])
      }
    }
  }
})

test('Exploration keeps central agendas in play below the initial accesses and conserves both lists', () => {
  for (let i = 0; i < 32; i++) {
    const make = (variant: 'grip' | 'installed') =>
      breakerLesson('dry/' + i, i, 'varied', variant, false, true, true)
    const a = make('grip'), b = make('installed')
    for (const { game, corp, runner } of [a, b]) {
      inventory(game, corp, runner)
      assert.ok(game.corp.deck.length >= 5)
      assert.ok([...game.corp.hand, ...game.corp.deck.slice(0, 5)]
        .every(p => cards[p.id].type !== 'agenda'))
      assert.equal(cards[game.servers.find(s => s.id === 'remote1')!.root[0].id].type, 'agenda')
    }
    assert.deepEqual(a.game.corp.deck.map(p => p.id), b.game.corp.deck.map(p => p.id))
    assert.deepEqual([a.guard, a.breaker, a.runner], [b.guard, b.breaker, b.runner])
  }
})

test('Committed diagnostics charge the run and stop before solving the encounter', () => {
  for (const manual of [false, true]) {
    const make = (variant: 'installed' | 'committed') => breakerLesson('breaker-probe-a/88', 88, 'varied', variant, manual).game
    const direct = make('installed'), continued = make('committed')
    for (let i = 0; i < 6 && direct.project(direct.actingSeat).phase !== 'action'; i++) move(direct, 'continue')
    move(direct, 'run', 'remote1')
    assert.equal(continued.runner.clicks, direct.runner.clicks)
    assert.equal(continued.project('runner').run?.server, 'remote1')
    assert.equal(continued.actingSeat, direct.actingSeat)
    const state = (g: Match) => encode(g.project(g.actingSeat), {}, {})
    assert.deepEqual(state(direct), state(continued))
  }
})

test('Runner can pay the actual install, pump and break costs to steal for the win', () => {
  for (const pool of ['standard', 'varied'] as const) {
    for (let i = 0; i < 16; i++) {
      for (const variant of ['grip', 'installed', 'open', 'committed'] as const) {
        const { game: g, breaker } = breakerLesson('lesson/' + i, i, pool, variant, i % 6 === 0, true)
        let install = variant === 'grip', broke = false
        for (let step = 0; step < 35 && !g.winner; step++) {
          const v = g.project(g.actingSeat)
          const move = v.phase === 'action'
            ? v.actions.find(a => install ? a.kind === 'play' && a.id === breaker : a.kind === 'run' && a.server === 'remote1')
            : v.actions.find(a => a.kind === 'dynamic-ability' && a.id === breaker)
              ?? v.actions.find(a => a.access === 'steal' || a.kind === 'continue')
          assert.ok(move)
          if (move.kind === 'play') install = false
          if (move.kind === 'dynamic-ability') broke = true
          g.apply(v.side, move.key)
        }
        assert.equal(broke, variant !== 'open')
        assert.equal(g.winner, 'runner')
        assert.equal(g.winCondition, 'points')
      }
    }
  }
})

test('One credit bridges the quoted break cost without changing the installed position', () => {
  assert.throws(() => breakerLesson('price', 0, 'varied', 'grip', false, true, false, -1), /installed/)
  // Include an opening where the Corp can remove clicks before the first Runner action.
  for (const i of [0, 2, 5, 12, 13, 29, 35, 41, 58]) {
    const deal = 'price-a/' + i
    const reference = breakerLesson(deal, i, 'varied', 'installed', false, true, false, 0)
    for (const [offset, credit] of [[-1, false], [-1, true], [0, false], [1, false]] as const) {
      const { game: g, breaker, required } = breakerLesson(deal, i, 'varied', 'installed', false, true, false, offset)
      assert.ok(required && required === reference.required)
      assert.equal(g.actingSeat, 'runner')
      assert.equal(g.runner.credits, required + offset)
      assert.equal(g.runner.clicks, 2)
      for (const side of ['runner', 'corp'] as const) {
        const a = g.project(side), b = reference.game.project(side)
        assert.deepEqual(a.servers, b.servers)
        assert.deepEqual(a.rig, b.rig)
        assert.deepEqual(a[side].hand, b[side].hand)
      }
      if (credit) move(g, 'credit')
      let launched = false, broke = false
      const affordable = credit || offset >= 0
      for (let step = 0; step < 32 && !g.winner; step++) {
        const v = g.project(g.actingSeat)
        if (v.active !== 'runner' || (v.phase === 'action' && launched)) break
        const full = v.actions.find(a => a.id === breaker && a.dynamic === 'auto-pump-and-break')
        if (full) {
          assert.equal(full.creditCost, required)
          broke = true
        }
        const next = v.phase === 'action' ? v.actions.find(a => a.kind === 'run' && a.server === 'remote1')
          : full ?? v.actions.find(a => a.access === 'steal' || a.kind === 'continue' || a.mode === 'decline')
        assert.ok(next)
        if (next.kind === 'run') launched = true
        g.apply(v.side, next.key)
      }
      assert.ok(launched)
      assert.equal(broke, affordable)
      assert.equal(g.winner === 'runner', affordable)
    }
  }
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
