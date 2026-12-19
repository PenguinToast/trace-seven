import { Match } from '../../engine.ts'
import { packBoard } from '../../engine/playback.ts'
import { checkStoredBoard } from '../../engine/replayBoard.ts'
import { decks } from '../../catalog.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import type { Decision } from '../../engine/api.ts'
import { add, activate, exercise, fixture, identity, install, pass, pick, start, step, use } from '../rulings/corpRulingsHelpers.ts'

function runner() {
  const g = fixture()
  g.serial = 7
  g.active = 'runner'
  g.runner.credits = 30
  g.runner.clicks = 4
  g.corp.hand = []
  g.corp.deck = []
  for (let i = 0; i < 10; i++) add(g, 'hedge_fund', 'deck')
  identity(g, 'iain_stirling_retired_spook')
  return g
}
function yes(d: Decision) {
  const i = d.options.findIndex(t => t.answer)
  return i >= 0 ? i : pass(d)
}

test('NRDB 152 · Populist Rally needs a Seedy card and cannot reduce next turn below zero clicks', () => {
  const g = runner(), p = add(g, 'populist_rally')
  assert.ok(!g.canPlay(p))
  install(g, 'scrubber')
  g.flags.nextClicks = -2
  assert.ok(g.canPlay(p))
  exercise(g.play(p))
  assert.equal(g.flags.nextClicks, -3)
  const next = add(g, 'populist_rally')
  assert.ok(g.canPlay(next))
  exercise(g.play(next))
  exercise(g.beginTurn('corp', g.corp), pass)
  assert.equal(g.corp.clicks, 0)
})

test('NRDB 334 · Mind’s Eye gains eXer accesses without a run and never accesses the root', () => {
  const g = runner(), eye = install(g, 'minds_eye')
  install(g, 'exer')
  const root = install(g, 'crisium_grid', 'rd')
  eye.counters.power = 3
  add(g, 'project_atlas', 'deck'); add(g, 'project_atlas', 'deck')
  let count = 0
  use(g, eye, d => { if (d.phase === 'access') count++; return pass(d) })
  assert.equal(count, 2)
  assert.equal(root.zone, 'installed')
  assert.equal(g.runner.points, 4)
  assert.equal(g.flags.success, undefined)
})

test('NRDB 488 · Installing eXer via Pantograph after stealing cannot increase the current breach', () => {
  const g = runner(), e = add(g, 'exer')
  install(g, 'pantograph')
  add(g, 'project_atlas', 'deck'); add(g, 'project_atlas', 'deck')
  exercise(g.makeRun('rd'), d => d.options.some(o => o.card === e.uid) ? pick(d, e) : pass(d))
  assert.equal(e.zone, 'installed')
  assert.equal(g.runner.points, 2)
})

test('NRDB 335 · Mâché charges for trash at access but ignores a later trash of an accessed card', () => {
  const g = runner(), p = install(g, 'mache'), old = add(g, 'pad_campaign', 'deck')
  exercise(g.makeRun('rd'), pass)
  exercise(g.trashMany([old], 'runner'), yes)
  assert.equal(p.counters.power || 0, 0)
  const fresh = add(g, 'pad_campaign', 'deck')
  exercise(g.makeRun('rd'), d => d.phase === 'access' ? pick(d, /Trash/) : yes(d))
  assert.equal(fresh.zone, 'discard')
  assert.equal(p.counters.power, 4)
})

test('NRDB 337 · Psych Mike counts the same card accessed twice through Shiro but excludes the root', () => {
  const g = runner()
  install(g, 'psych_mike')
  install(g, 'crisium_grid', 'rd')
  activate(g, install(g, 'shiro', 'rd'))
  g.corp.credits = 0
  let count = 0
  exercise(g.makeRun('rd'), d => { if (d.phase === 'access') count++; return yes(d) })
  assert.equal(count, 3)
  assert.equal(g.runner.credits, 32)
})

test('NRDB 563 584 · Steve cannot install a recovered Utopia Shard for the HQ success that returned it', () => {
  const g = runner()
  identity(g, 'steve_cambridge_master_grifter')
  const p = add(g, 'utopia_shard', 'discard'), q = add(g, 'sure_gamble', 'discard')
  add(g, 'project_atlas')
  exercise(g.makeRun('hq'), d => d.options.some(o => o.card === p.uid || o.card === q.uid) ? pick(d, q, p) : yes(d))
  assert.equal(g.runner.points, 2)
  assert.equal(p.zone, 'hand')
  exercise(g.makeRun('hq'), yes)
  assert.equal(p.zone, 'installed')
})

test('NRDB 64 · Stock Buy-Back in Subcontract or Accelerated Diagnostics stops the parent operation', () => {
  for (const id of ['subcontract', 'accelerated_diagnostics']) {
    const g = fixture()
    start(g)
    g.runner.tags = 1
    g.addToScore(add(g, 'project_atlas'), 'runner')
    const zone = id === 'subcontract' ? 'hand' : 'deck'
    const extra = add(g, 'hedge_fund', zone), buy = add(g, 'stock_buy_back', zone), outer = add(g, id)
    const credits = g.corp.credits
    exercise(g.play(outer), d => pick(d, buy, extra))
    assert.equal(extra.zone, zone)
    assert.equal(buy.zone, 'discard')
    assert.equal(outer.zone, 'discard')
    assert.equal(g.corp.clicks, 0)
    assert.equal(g.corp.credits, credits - outer.card.cost! - buy.card.cost! + 3)
  }
})

test('NRDB 199 · Exchanging a scored Merger and stolen Global Food Initiative draws the game at seven points each', () => {
  const g = new Match('exchange', decks.mirror, decks.docklands, undefined, undefined, true)
  const merger = add(g, 'merger'), food = add(g, 'global_food_initiative')
  for (const side of ['corp', 'runner'] as const) {
    g.addToScore(add(g, 'project_atlas'), side)
    g.addToScore(add(g, 'project_atlas'), side)
    g.addToScore(side === 'corp' ? merger : food, side)
    g.check()
    assert.equal(g[side].points, 6)
  }
  const exchange = add(g, 'exchange_of_information')
  g.runner.tags = 1
  start(g)
  step(g, 'play', exchange)
  for (const t of [merger, food]) g.apply('corp', g.project('corp').actions.find(a => a.card === t.uid)!.key)
  assert.equal(g.winner, 'draw')
  for (const side of ['corp', 'runner'] as const) {
    const view = g.project(side)
    const stored = { ...packBoard(view), actions: [] }
    checkStoredBoard(stored)
    assert.throws(() => checkStoredBoard({ ...stored, winner: 'corp' }))
    assert.equal(view.winner, 'draw')
    assert.equal(view.winCondition, 'simultaneousPoints')
    assert.equal(view.phase, 'finished')
    assert.equal(view.corp.points, 7)
    assert.equal(view.runner.points, 7)
    assert.equal(view.agendaWin, undefined)
    assert.throws(() => g.apply(side, 'concede'), /finished/)
  }
})

test('Eden and Hades Shard replace their own central breaches even with no credits', () => {
  const g = runner(), eden = add(g, 'eden_shard'), hades = add(g, 'hades_shard')
  const rd = add(g, 'project_atlas', 'deck'), archives = add(g, 'project_atlas', 'discard')
  g.runner.credits = 0
  exercise(g.makeRun('rd'), yes)
  assert.equal(eden.zone, 'installed')
  assert.equal(hades.zone, 'hand')
  assert.equal(rd.zone, 'deck')
  use(g, eden)
  assert.equal(eden.zone, 'discard')
  assert.equal(rd.zone, 'hand')
  assert.equal(g.corp.hand.length, 2)
  exercise(g.makeRun('archives'), yes)
  assert.equal(hades.zone, 'installed')
  assert.equal(archives.zone, 'discard')
  use(g, hades)
  assert.equal(hades.zone, 'discard')
  assert.ok(g.runner.scored.includes(archives))
  assert.equal(g.flags.success, 2)
})

test('Neutralize All Threats forces Miss Bones to fund the first installed trash but subsequent trashes are optional', () => {
  const g = runner()
  install(g, 'neutralize_all_threats')
  const bones = install(g, 'miss_bones')
  g.runner.credits = 0
  for (const [trash, left] of [[true, 8], [false, 8], [true, 4], [true, 0]] as const) {
    const asset = install(g, 'pad_campaign', 'new')
    exercise(g.makeRun(asset.server!), d => {
      if (d.phase === 'access') {
        if (bones.counters.credit === 12) assert.ok(d.options.every(o => o.access === 'trash'))
        return pick(d, trash ? /Trash/ : /Leave/)
      }
      return pass(d)
    })
    assert.equal(asset.zone, trash ? 'discard' : 'installed')
    assert.equal(bones.counters.credit || 0, left)
  }
  assert.equal(bones.zone, 'discard')
  assert.equal(g.runner.credits, 0)
})

test('Neutralize All Threats accesses two HQ cards but Miss Bones cannot pay for either one', () => {
  const g = runner()
  install(g, 'neutralize_all_threats')
  const bones = install(g, 'miss_bones')
  g.runner.credits = 0
  for (let i = 0; i < 3; i++) add(g, 'pad_campaign')
  exercise(g.makeRun('hq'), pass)
  assert.equal(g.flags.trashableAccess, 2)
  assert.equal(g.corp.hand.length, 3)
  assert.equal(bones.counters.credit, 12)
})

test('Gnat gains income at the beginning of the Runner turn with two cards, but not three', () => {
  const g = runner()
  identity(g, 'nathaniel_gnat_hall_one_of_a_kind')
  g.runner.hand = []
  add(g, 'sure_gamble')
  add(g, 'sure_gamble')
  exercise(g.emit('turnStart'))
  assert.equal(g.runner.credits, 31)
  g.active = 'corp'
  exercise(g.emit('turnStart'))
  assert.equal(g.runner.credits, 31)
  g.active = 'runner'
  add(g, 'sure_gamble')
  exercise(g.emit('turnStart'))
  assert.equal(g.runner.credits, 31)
})

test('Hot Pursuit pays only on HQ success and Kyuban pays only for passing its host', () => {
  for (const stopped of [true, false]) {
    const g = runner(), wall = install(g, 'ice_wall', 'hq'), k = install(g, 'kyuban')
    assert.equal(k.host, wall)
    install(g, 'enigma', 'hq')
    if (stopped) activate(g, wall)
    const event = add(g, 'hot_pursuit'), target = add(g, 'project_atlas')
    exercise(g.play(event), pass)
    assert.equal(g.runner.credits, 30 - event.card.cost! + (stopped ? 0 : 11))
    assert.equal(g.runner.tags, stopped ? 0 : 1)
    assert.equal(g.runner.scored.includes(target), !stopped)
  }
})

test('Akshara Sareen increases both players’ click allotments at the start of their turn', () => {
  for (const side of ['corp', 'runner'] as const) {
    const g = fixture()
    g.active = side
    install(g, 'akshara_sareen')
    start(g)
    assert.equal(g[side].clicks, side === 'corp' ? 4 : 5)
  }
})
