import assert from 'node:assert/strict'
import test from 'node:test'
import type { Match } from '../../engine.ts'
import type { Piece } from '../../engine/api.ts'
import { english } from '../../engine/messages.ts'
import type { Side } from '../../types.ts'
import { add, fixture, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

function lastClick(side: Side) {
  const g = fixture(true)
  g.active = side
  start(g)
  while (g[side].hand.length > g.handSize(side)) g.move(g[side].hand.at(-1)!, 'deck')
  g[side].clicks = 1
  return g
}

function endTurn(g: Match) {
  step(g, 'credit')
  step(g, 'end-turn')
}

// All three views must be identical to passing without choosing. In
// particular, the Runner mustn't learn which unrezzed card was selected.
function queueTarget(g: Match, source: Piece, target: Piece) {
  const side = source.owner, other = side === 'corp' ? 'runner' : 'corp'
  const view = g.project(side)
  assert.equal(view.earlyChoice?.id, source.id)
  const select = view.actions.find(a => a.kind === 'select' && a.card === target.uid)
  assert.ok(select)
  const pass = reopen(g)
  step(pass, 'continue')
  assert.equal(g.apply(side, select.key), 'deferred')
  assert.equal(g.project(side).earlyChoice?.state, 'queued')
  for (const seat of [other, 'omni', 'spectator'] as const)
    assert.deepEqual(g.project(seat), pass.project(seat))
}

test('Both Corp grids can advance a private slot, including one of two copies of the same ice', () => {
  for (const id of ['la_costa_grid', 'cayambe_grid']) {
    const g = lastClick('runner')
    const grid = live(g, id)
    if (id === 'cayambe_grid') install(g, 'palisade', grid.server)
    const target = install(g, id === 'cayambe_grid' ? 'palisade' : 'offworld_office', grid.server)
    g.apply('runner', 'stop/start-window/always')
    endTurn(g)
    queueTarget(g, grid, target)
    if (id === 'cayambe_grid') {
      const notice = g.project('corp').earlyChoice!
      assert.equal(notice.state, 'queued')
      assert.match(english(notice.answer), /ice 2/)
    }
    assert.ok(!target.counters.advancement)
    for (const game of [g, reopen(g)]) {
      step(game, 'continue')
      const advanced = game.installed('corp').filter(p => p.counters.advancement)
      assert.deepEqual(advanced.map(p => p.uid), [target.uid])
      const cards = game.project('runner').servers.flatMap(s => [...s.root, ...s.ice])
      assert.equal(cards.find(p => p.uid === target.uid)!.id, undefined)
    }
  }
})

test('A queued Cayambe answer survives a timing upgrade and only live play offers the next target early', () => {
  const g = lastClick('runner')
  Reflect.set(g, 'timingVersion', 4)
  live(g, 'cayambe_grid', 'rd')
  install(g, 'palisade', 'rd').counters.advancement = 1
  const outer = install(g, 'palisade', 'rd')
  g.apply('corp', 'stop/approach-server/always')
  g.runner.clicks = 2
  step(g, 'credit')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  for (let i = 0; i < 2; i++) {
    step(g, 'continue') // Leave unrezzed.
    step(g, 'continue') // Approach the next ice or R&D.
  }
  const v = g.project('runner')
  assert.equal(v.earlyChoice?.id, 'cayambe_grid')
  g.apply('runner', v.actions.find(a => a.answer === false)!.key)
  // Old saves identified the trigger from the card and priority window alone.
  Reflect.deleteProperty(g.priorityIntent!, 'event')
  Reflect.deleteProperty(g.priorityIntent!, 'key')
  const resumed = reopen(g)
  const playing = reopen(g)
  playing.resumeTiming()
  assert.deepEqual(playing.frame(), resumed.frame())
  step(playing, 'continue')
  assert.equal(playing.run, undefined)
  step(playing, 'end-turn')
  assert.equal(playing.project('corp').earlyChoice?.id, 'cayambe_grid')
  assert.equal(playing.project('corp').stops?.['approach-server'], 'always')
  step(playing, 'select', outer)
  assert.equal(playing.installed('corp').find(p => p.uid === outer.uid)!.counters.advancement, 1)

  step(resumed, 'continue')
  assert.equal(resumed.run, undefined)
  step(resumed, 'end-turn')
  assert.equal(resumed.project('corp').earlyChoice, undefined)
  assert.equal(resumed.project('corp').window, undefined)
  step(resumed, 'select', outer)
  assert.equal(resumed.installed('corp').find(p => p.uid === outer.uid)!.counters.advancement, 1)
})

test('Excavator allows rezzing a target before choosing, and a Runner play cancels the trash', () => {
  const g = lastClick('runner')
  const excavator = live(g, 'svyatogor_excavator')
  const first = install(g, 'spin_doctor', 'new')
  const second = install(g, 'palisade', 'rd')
  const lunch = install(g, 'no_free_lunch')
  g.apply('runner', 'stop/start-window/always')
  endTurn(g)
  assert.ok(g.project('corp').actions.some(a => a.kind === 'select' && a.card === first.uid))
  step(g, 'rez', first)
  assert.ok(first.rezzed)
  const balance = g.corp.credits
  queueTarget(g, excavator, first)
  step(g, 'ability', lunch)
  assert.equal(g.project('corp').earlyChoice?.state, 'interrupted')
  assert.equal(g.corp.credits, balance)
  if (g.actingSeat === 'runner') step(g, 'continue')
  step(g, 'select', second)
  if (g.actingSeat === 'runner') step(g, 'continue')
  assert.equal(first.zone, 'installed')
  assert.equal(second.zone, 'discard')
  assert.equal(g.corp.credits, balance + 3)
})

test('Runner start-of-turn returns and hosting commit after Corp priority and survive a restart', () => {
  for (const id of ['asmund_pudlat', 'urban_art_vernissage', 'gamedragon_pro']) {
    const g = lastClick('corp')
    if (id === 'asmund_pudlat') add(g, 'leech', 'deck')
    if (id === 'urban_art_vernissage') install(g, 'palisade', 'rd')
    const source = install(g, id)
    const target = id === 'asmund_pudlat' ? g.hosted(source)[0]
      : install(g, id === 'urban_art_vernissage' ? 'hush' : 'cleaver')
    g.apply('corp', 'stop/start-window/always')
    endTurn(g)
    const decline = reopen(g)
    step(decline, 'choice')
    step(decline, 'continue')
    assert.deepEqual(decline.runner.hand.map(p => p.uid), g.runner.hand.map(p => p.uid))
    assert.equal(decline.rig.find(p => p.uid === source.uid)!.host, undefined)

    queueTarget(g, source, target)
    const resumed = reopen(g)
    step(resumed, 'continue')
    const installed = resumed.rig.find(p => p.uid === source.uid)
    if (id === 'gamedragon_pro') assert.equal(installed?.host?.uid, target.uid)
    else {
      // Returning to a private hand replaces the public copy identifier.
      assert.equal(resumed.runner.hand.length, g.runner.hand.length + 1)
      assert.ok(resumed.runner.hand.some(p => p.id === target.id && p.uid !== target.uid))
      if (id === 'urban_art_vernissage') assert.equal(installed?.counters.credit, 2)
      else assert.ok(resumed.runner.discard.some(p => p.id === id))
    }
  }
})

test('Paladin can still use a prospective trash target and reconsider the remaining cards', () => {
  const g = lastClick('runner')
  const paladin = install(g, 'paladin_poemu')
  const lunch = install(g, 'no_free_lunch')
  paladin.counters.credit = 3
  endTurn(g)
  const v = g.project('runner')
  const target = v.actions.find(a => a.kind === 'select' && a.card === lunch.uid)!
  assert.ok(target)
  const balance = g.runner.credits
  step(g, 'ability', lunch)
  assert.equal(g.runner.credits, balance + 3)
  assert.equal(g.project('runner').earlyChoice?.id, paladin.id)
  assert.throws(() => g.apply('runner', target.key), /stale/)
  step(g, 'select', paladin)
  assert.equal(paladin.zone, 'discard')
})

test('A lone forced advancement stays automatic and a lone Paladin trash still needs a decision', () => {
  for (const id of ['la_costa_grid', 'cayambe_grid']) {
    const g = lastClick('runner')
    const grid = live(g, id)
    const target = id === 'cayambe_grid' ? install(g, 'palisade', grid.server) : grid
    endTurn(g)
    assert.equal(target.counters.advancement, 1)
    assert.equal(g.project('corp').phase, 'action')
  }
  const g = lastClick('runner')
  const paladin = install(g, 'paladin_poemu')
  paladin.counters.credit = 3
  g.apply('corp', 'stop/end-window/always')
  endTurn(g)
  queueTarget(g, paladin, paladin)
  assert.equal(paladin.zone, 'installed')
  step(g, 'continue')
  assert.equal(paladin.zone, 'discard')
})
