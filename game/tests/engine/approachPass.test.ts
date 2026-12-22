import { reopen } from './restore.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { add, install, live, scored, start, step } from '../rulings/corpRulingsHelpers.ts'

function opening(hand: string) {
  const g = new Match('approach', decks.mirror, { ...decks.docklands, identity: 'arissana_rocha_nahu_street_artist' })
  g.active = 'runner'
  start(g)
  g.runner.credits = g.corp.credits = 20
  for (const p of g.runner.hand.slice()) g.move(p, 'deck')
  if (hand) add(g, hand)
  install(g, 'cleaver')
  return g
}

function movement(hand = 'malandragem', swap = false, inner = 'palisade') {
  const g = opening(hand)
  install(g, inner, 'rd')
  live(g, 'palisade', 'rd')
  if (swap) {
    scored(g, 'project_yagi_uda', 1)
    add(g, 'diviner')
  }
  step(g, 'credit')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  if (hand) step(g, 'continue')
  if (swap) step(g, 'continue')
  step(g, 'dynamic-ability')
  assert.equal(g.project('runner').phase, 'movement')
  return g
}

function shortcut(g: Match) {
  const v = g.project(g.actingSeat)
  const a = v.actions.find(o => o.passOnApproach)!
  assert.equal(a.kind, v.side === 'runner' ? 'continue' : 'rez')
  return g.apply(v.side, a.key, { passOnApproach: true })
}

test('A Runner shortcut covers one approach and a fresh rez reopens the install and its bluff', () => {
  const games = [movement(), movement('sure_gamble')]
  for (const g of games) {
    assert.ok(g.project('runner').actions.some(a => a.kind === 'jack-out' && !a.passOnApproach))
    shortcut(g)
    assert.equal(g.actingSeat, 'corp')
    assert.equal(g.project('corp').window, 'approach-ice')
  }
  const [g, bluff] = games
  assert.deepEqual(g.project('corp'), bluff.project('corp'))
  for (const game of games) {
    step(game, 'rez')
    assert.equal(game.project('runner').window, 'approach-ice')
    const { actions } = game.project('runner')
    assert.equal(actions.some(a => a.id === game.runner.identity.id), game === g)
    assert.ok(actions.some(a => a.id === 'cleaver' && a.dynamic === 'pump' && a.secondary))
  }
  assert.deepEqual(g.project('corp'), bluff.project('corp'))
  step(g, 'ability')
  step(g, 'select')
  const spend = g.project('runner').actions.find(a => a.label === 'Spend 1 power counter')!
  g.apply('runner', spend.key)
  assert.ok(g.run?.pastIce?.bypassed)
  assert.ok(!g.project('runner').actions.some(a => a.passOnApproach))
  step(bluff, 'continue')
  step(bluff, 'dynamic-ability')
  shortcut(bluff)
  assert.equal(bluff.project('runner').phase, 'access')
})

test('Yagi still gets the same swap window with a real Arissana install or a bluff', () => {
  const games = ['hush', 'sure_gamble'].map(hand => {
    const g = opening(hand)
    const server = install(g, 'superconducting_hub', 'new').server!
    live(g, 'palisade', server)
    live(g, 'palisade', server)
    scored(g, 'project_yagi_uda', 1)
    add(g, 'diviner')
    step(g, 'credit')
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === server)!.key)
    step(g, 'continue') // Corp before the outer ice
    step(g, 'continue') // Runner on approach
    step(g, 'dynamic-ability')
    shortcut(g)
    assert.equal(g.project('corp').window, 'inward')
    assert.ok(g.project('corp').actions.some(a => a.id === 'project_yagi_uda'))
    return g
  })
  assert.deepEqual(games[0].project('corp'), games[1].project('corp'))
  for (const g of games) {
    step(g, 'continue')
    assert.equal(g.project('runner').window, 'encounter-ice')
    assert.ok(g.project('runner').actions.some(a => a.dynamic === 'auto-pump-and-break'))
  }
})

test('A plain Corp pass preserves the quoted approach across a restart', () => {
  const g = movement(), prior = movement()
  for (const m of [g, prior]) m.apply('corp', 'stop/inward/always')
  shortcut(g)
  const restored = reopen(g)
  assert.equal(g.project('corp').window, 'inward')
  step(prior, 'continue')
  assert.deepEqual(prior.project('corp'), g.project('corp'))
  step(prior, 'continue')
  assert.equal(prior.actingSeat, 'runner')
  assert.equal(prior.project('runner').window, 'approach-ice')

  for (const game of [g, restored]) step(game, 'continue')
  assert.deepEqual(g.frame(), restored.frame())
  assert.equal(g.actingSeat, 'corp')
  assert.equal(g.project('corp').window, 'approach-ice')
  step(g, 'rez')
  assert.ok(g.project('runner').actions.some(a => a.id === 'arissana_rocha_nahu_street_artist'))
})

test('An intervening rez cancels the Runner pass even when the install options stay the same', () => {
  const g = movement()
  const asset = install(g, 'nico_campaign', 'new')
  g.apply('corp', 'stop/inward/always')
  shortcut(g)
  step(g, 'rez', asset)
  if (g.actingSeat === 'corp') step(g, 'continue')
  assert.equal(g.actingSeat, 'runner')
  assert.equal(g.project('runner').window, 'approach-ice')
  assert.ok(g.project('runner').actions.some(a => a.id === 'arissana_rocha_nahu_street_artist'))
})

test('A saved pass for a bluff cannot decline a newly available install', () => {
  const bluff = movement('sure_gamble')
  bluff.apply('corp', 'stop/inward/always')
  shortcut(bluff)
  const restored = reopen(bluff)
  add(restored, 'hush')
  step(restored, 'continue')
  assert.equal(restored.actingSeat, 'runner')
  assert.equal(restored.project('runner').window, 'approach-ice')
  assert.ok(restored.project('runner').actions.some(a => a.id === 'arissana_rocha_nahu_street_artist'))
})

test('Rez & pass covers only the Corp follow-up and a fresh install reopens Yagi', () => {
  const g = movement('malandragem', true)
  shortcut(g)
  const restored = reopen(g)
  const rez = g.project('corp').actions.find(a => a.kind === 'rez')!
  const credits = g.corp.credits
  for (const game of [g, restored]) shortcut(game)
  assert.deepEqual(g.frame(), restored.frame())
  assert.equal(g.corp.credits, credits - rez.creditCost!)
  assert.equal(g.actingSeat, 'runner')
  step(g, 'ability')
  step(g, 'select')
  assert.equal(g.project('corp').window, 'approach-ice')
  assert.ok(g.project('corp').actions.some(a => a.id === 'project_yagi_uda'))
  const ordinary = movement('malandragem', true)
  step(ordinary, 'continue')
  assert.equal(ordinary.actingSeat, 'runner')
  step(ordinary, 'continue')
  step(ordinary, 'rez')
  assert.equal(ordinary.actingSeat, 'corp')
  assert.ok(ordinary.project('corp').actions.some(a => a.id === 'project_yagi_uda'))
})

test('Rez & pass spends the last ice rez in its preview, so Rime cannot reopen the Corp window', () => {
  const g = opening('malandragem')
  const rime = install(g, 'rime', 'rd'), outer = install(g, 'palisade', 'rd')
  scored(g, 'project_yagi_uda', 1)
  add(g, 'diviner')
  const emp = install(g, 'emp_device')
  step(g, 'credit')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  step(g, 'ability', emp)
  step(g, 'continue')
  const menu = g.project('corp').actions
  assert.ok(menu.some(a => a.kind === 'rez' && a.card === rime.uid))
  const rez = menu.find(a => a.kind === 'rez' && a.card === outer.uid)!
  assert.ok(rez.passOnApproach)
  for (const game of [g, reopen(g)]) {
    game.apply('corp', rez.key, { passOnApproach: true })
    assert.equal(game.actingSeat, 'runner')
    assert.equal(game.project('runner').window, 'approach-ice')
    step(game, 'ability')
    step(game, 'select')
    const fresh = game.project('corp').actions
    assert.ok(fresh.some(a => a.id === 'project_yagi_uda'))
    assert.ok(!fresh.some(a => a.kind === 'rez' && a.card === rime.uid))
  }
})

test('Manual stops, approach triggers and complicated rezzes cannot be passed by a shortcut', () => {
  const empty = movement('')
  const trigger = movement()
  live(trigger, 'mitra_aman', 'rd')
  const special = movement('malandragem', true, 'hakarl_1_0')
  shortcut(special)
  const plain = movement()
  shortcut(plain)
  const held = movement(), manual = movement(), inward = movement()
  held.apply('runner', 'hold')
  manual.apply('runner', 'stop/approach-ice/always')
  inward.apply('runner', 'stop/inward/always')
  for (const g of [empty, trigger, special, plain, held, manual, inward]) {
    const v = g.project(g.actingSeat)
    assert.ok(!v.actions.some(a => a.passOnApproach))
    const a = v.actions.find(a => a.kind === (v.side === 'corp' ? 'rez' : 'continue'))!
    assert.ok(a)
    const before = g.frame()
    assert.throws(() => g.apply(v.side, a.key, { passOnApproach: true }), /cannot be passed/)
    assert.deepEqual(g.frame(), before)
  }
})

test('A boost retained by GameDragon stays available without interrupting an approach shortcut', () => {
  const g = movement()
  install(g, 'gamedragon_pro').host = g.rig.find(p => p.id === 'cleaver')
  shortcut(g)
  assert.equal(g.actingSeat, 'corp')
  step(g, 'rez')
  assert.ok(g.project('runner').actions.some(a => a.dynamic === 'pump'))
})

test('Rez & pass quotes the Rime bluff using the subtypes on the ice with Chromatophores', () => {
  const g = new Match('hosted', decks.mirror, decks.docklands)
  g.active = 'runner'
  start(g)
  install(g, 'palisade', 'rd')
  const ice = install(g, 'tithe', 'rd')
  install(g, 'unity')
  install(g, 'chromatophores').host = ice
  step(g, 'credit')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  assert.equal(g.actingSeat, 'corp')
  shortcut(g)
  assert.equal(g.project('runner').window, 'encounter-ice')
})
