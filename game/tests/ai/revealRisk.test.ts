import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { scoringDefense } from '../../ai/corp/defense.ts'
import { revealRisk } from '../../ai/corp/revealRisk.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

function contest(ice: string, list: Record<string, number>) {
  const g = fixture()
  g.active = 'corp'
  g.runner.extraPoints = g.goal - 2
  g.check()
  const room = rez(g, ice, 'new').server!
  const target = add(g, 'project_ingatan')
  function risk(held: string[] = [], f = target) {
    const x = context(g.project('corp'), 'hard', {}, list)
    const s = x.server(room)!
    const known = { ...x, opponent: { ...x.opponent!, held } }
    return revealRisk(known, s, x.face(f.uid)!, scoringDefense(known, s, 12), 12)
  }
  return { g, room, risk }
}

test('Discounted Sang Kancil and Overclock open N-Pot with two clicks left for Manegarm', () => {
  const { g, room, risk } = contest('n_pot', { sang_kancil: 2, overclock: 2, dzmz_optimizer: 1, sure_gamble: 6 })
  rez(g, 'manegarm_skunkworks', room)
  put(g, 'dzmz_optimizer')
  add(g, 'overclock')
  add(g, 'sang_kancil')
  g.runner.credits = 3
  // Four successful pairs among 45 equally likely grips. Neither
  // card alone pays for three live subs and the gate.
  assert.ok(Math.abs(risk() - 4 / 45) < 1e-10)
  assert.ok(Math.abs(risk(['sang_kancil']) - 2 / 9) < 1e-10)
  const both = ['sang_kancil', 'overclock']
  assert.equal(risk(both), 1)
  assert.equal(risk(both, add(g, 'melies_city_luxury_line')), 0)
  g.runner.credits = 2
  assert.equal(risk(both), 0)
  // At four credits, a basic credit and Overclock alone pay all nine.
  // Grips with both cards are already included in the single-card odds.
  g.runner.credits = 4
  assert.ok(Math.abs(risk() - 17 / 45) < 1e-10)
})

test('Digging for one marked break costs a click and cannot answer two separate ice', () => {
  const { g, room, risk } = contest('palisade', { boomerang: 1, sure_gamble: 7 })
  // Two draws, one install, one run. A steal click leaves only one draw.
  assert.equal(risk(), 2 / 8)
  const melies = add(g, 'melies_city_luxury_line')
  assert.equal(risk([], melies), 1 / 8)
  rez(g, 'palisade', room)
  assert.equal(risk(), 0)
})

test('A newly hosted Botulus has one counter and a copy in the heap cannot be drawn', () => {
  const { g, risk } = contest('palisade', { botulus: 1, sure_gamble: 7 })
  assert.equal(risk(), 2 / 8)
  add(g, 'botulus', 'discard').faceup = true
  assert.equal(risk(), 0)
  const double = contest('kessleroid', { botulus: 1, sure_gamble: 7 })
  assert.equal(double.risk(), 0)
})

test('Clicks spent on Brân leave only the credit payment at Manegarm', () => {
  const { g, room, risk } = contest('bran_1_0', { sure_gamble: 8 })
  rez(g, 'manegarm_skunkworks', room)
  g.runner.credits = 3
  assert.equal(risk(), 0)
  g.runner.credits = 4
  assert.equal(risk(), 1)
  assert.equal(risk([], add(g, 'melies_city_luxury_line')), 0)
})

test('A marked Boomerang opens Sleipnir if the Runner can pay for the outer ice and steal', () => {
  const { g, room, risk } = contest('sleipnir', { boomerang: 1, propeller: 1, sure_gamble: 8 })
  put(g, 'boomerang')
  rez(g, 'tatu_bola', room)
  rez(g, 'manegarm_skunkworks', room)
  put(g, 'propeller')
  const prize = add(g, 'melies_city_luxury_line')
  // Two clicks for Manegarm, one to run and one to steal leave no time
  // to gain the credit for Tatu-Bola. On Sleipnir only the last sub stops access.
  g.runner.credits = 0
  assert.equal(risk([], prize), 0)
  g.runner.credits = 1
  assert.equal(risk([], prize), 1)
})

test('Boomerang can break both stops on Boto only if the grip survives its net damage', () => {
  const { g, risk } = contest('boto', { boomerang: 1, sure_gamble: 8 })
  put(g, 'boomerang')
  for (const f of [...g.runner.deck]) g.move(f, 'discard')
  add(g, 'sure_gamble')
  assert.equal(risk(), 0)
  add(g, 'sure_gamble')
  assert.equal(risk(), 1)
})

test('Avoid offering a winning steal when the Runner can draw through Doomscroll and pay for Ping', () => {
  const list = { rising_tide: 1, sure_gamble: 8 }
  const { g, room, risk } = contest('ping', list)
  put(g, 'doomscroll', room)
  put(g, 'rising_tide')
  g.runner.credits = 0
  g.corp.clicks = 2
  g.runner.extraPoints = g.goal - 1
  g.check()
  function attempts() {
    const options = [...g['basics']('corp')]
    const choose = hardPilot(g, 'corp', list)
    return options[choose({ phase: 'action', side: 'corp', options })].server === room
  }
  // With a tag already in play, three draws leave no click to fund Ping.
  g.runner.tags = 1
  assert.equal(risk(), 0)
  assert.ok(attempts())
  // With no tag, the last two damage won't fire. One draw is enough.
  g.runner.tags = 0
  assert.equal(risk(), 1)
  assert.ok(!attempts())
})

test('Reserve grip for a nonwinning Fujii steal after taking unbroken damage', () => {
  const { g, room, risk } = contest('ping', { rising_tide: 1, sure_gamble: 8 })
  rez(g, 'bathynomus', room)
  put(g, 'rising_tide')
  const prize = add(g, 'fujii_asset_retrieval')
  add(g, 'sure_gamble')
  g.runner.credits = 0
  assert.equal(risk([], prize), 1)
  g.runner.extraPoints = 0
  g.check()
  assert.equal(risk([], prize), 0)
})

test('Newly drawn cards must cover both Doomscroll and Audrey’s strength on the inner Palisade', () => {
  const { g, room, risk } = contest('palisade', { audrey_v2: 1, sure_gamble: 8 })
  rez(g, 'doomscroll', room)
  put(g, 'audrey_v2').counters.virus = 1
  g.runner.credits = 0
  g.runner.tags = 1
  // Three draws before the run. Three cards absorb damage and
  // another two raise Audrey to the remote Palisade's strength.
  add(g, 'sure_gamble')
  assert.equal(risk(), 0)
  add(g, 'sure_gamble')
  assert.equal(risk(), 1)
})

test('An in-run tutor leaves Arissana an extra click to pay for a barrier and a two-click gate', () => {
  const list = { self_modifying_code: 3, gauss: 1 }
  const { g, room, risk } = contest('palisade', list)
  rez(g, 'manegarm_skunkworks', room)
  add(g, 'self_modifying_code')
  g.runner.credits = 4
  const known = ['self_modifying_code']
  assert.ok(risk(known) < 1)
  g.runner.identity.id = 'arissana_rocha_nahu_street_artist'
  assert.equal(risk(known), 1)
  add(g, 'gauss', 'discard').faceup = true
  assert.equal(risk(known), 0)
})
