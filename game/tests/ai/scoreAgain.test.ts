import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { cardAbilities } from '../../engine/actions.ts'
import { library } from '../../lists.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

function table(list: Record<string, number> = { sure_gamble: 3 }, corp?: string) {
  const g = fixture(corp)
  g.active = 'corp'
  g.corp.clicks = 3
  const pilot = hardPilot(g, 'corp', list)
  function pick() {
    const options = [...g['basics']('corp'), ...cardAbilities(g, 'corp', { phase: 'action', rez: true, score: true })]
    return options[pilot({ phase: 'action', side: 'corp', options })]
  }
  function act() {
    const a = pick()
    play(a.exec!(), pilot)
    return a
  }
  function nextTurn() {
    g.turn++
    g.serial += 2
    g.corp.clicks = 3
  }
  return { g, pick, act, nextTurn }
}

test('Pay for the first rez and two advances now to install again on the scoring turn', () => {
  const { g, pick, act, nextTurn } = table()
  const wall = put(g, 'palisade', 'new')
  const next = add(g, 'project_ingatan')
  const pays = add(g, 'offworld_office')
  g.corp.credits = 7
  assert.equal(pick().card, pays.uid)
  act()
  assert.equal(act().kind, 'advance')
  assert.equal(act().kind, 'advance')
  play(g.rez(wall))
  assert.equal(g.corp.credits, 2)
  nextTurn()
  assert.equal(act().kind, 'advance')
  assert.equal(act().kind, 'advance')
  assert.equal(act().kind, 'score')
  assert.equal(pick().card, next.uid)
  assert.equal(act().server, wall.server)
})

test('Take three points in one scoring window over two smaller scores for the same total', () => {
  const { g, pick } = table()
  rez(g, 'palisade', 'new')
  g.corp.credits = 12
  add(g, 'offworld_office')
  add(g, 'superconducting_hub')
  const big = add(g, 'send_a_message')
  assert.equal(pick().card, big.uid)
})

test('Keep the first agenda concealed if the Runner can draw, install a fracter and run', () => {
  const { g, pick } = table({ marjanah: 3, sure_gamble: 8 })
  const ice = rez(g, 'palisade', 'new')
  put(g, 'project_ingatan', ice.server)
  add(g, 'project_ingatan')
  g.corp.clicks = 1
  g.runner.credits = 0
  assert.notEqual(pick().kind, 'advance')
  // The same protected series is worth a counter if it ends the game.
  g.corp.extraPoints = g.goal - 4
  g.check()
  assert.equal(pick().kind, 'advance')
  g.runner.credits = 5
  assert.equal(g.runner.hand.length, 0)
  assert.notEqual(pick().kind, 'advance')
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  assert.notEqual(pick().kind, 'advance')
})

test('Built to Last can earn money on a safe first counter and free a click for a second score', () => {
  const { g, act } = table(undefined, 'weyland_consortium_built_to_last')
  const wall = rez(g, 'palisade', 'new')
  put(g, 'project_ingatan', wall.server)
  add(g, 'project_ingatan')
  g.corp.credits = 10
  g.corp.clicks = 1
  assert.equal(act().kind, 'advance')
  assert.equal(g.corp.credits, 11)
})

test('Risk a rare answer to win a turn sooner, but never offer the winning steal for that click', () => {
  const { g, pick } = table({ boomerang: 1, sure_gamble: 15 })
  const wall = rez(g, 'palisade', 'new')
  put(g, 'project_ingatan', wall.server)
  add(g, 'project_ingatan')
  for (let i = 0; i < 7; i++) add(g, 'sure_gamble', 'deck')
  add(g, 'boomerang', 'deck')
  g.corp.clicks = 1
  g.corp.extraPoints = g.goal - 4
  g.check()
  // Two draws among sixteen unknown cards, then install and run.
  assert.equal(pick().kind, 'advance')
  g.runner.extraPoints = g.goal - 2
  g.check()
  assert.notEqual(pick().kind, 'advance')
})

test('Hermes can undo a protected advance by stealing from HQ', () => {
  const { g, pick } = table({ hermes: 1, sure_gamble: 8 })
  rez(g, 'palisade', 'rd')
  const wall = rez(g, 'palisade', 'new')
  put(g, 'project_ingatan', wall.server)
  add(g, 'project_ingatan')
  g.corp.extraPoints = g.goal - 4
  g.corp.clicks = 1
  g.check()
  assert.equal(pick().kind, 'advance')
  put(g, 'hermes')
  assert.notEqual(pick().kind, 'advance')
  rez(g, 'palisade', 'hq')
  assert.equal(pick().kind, 'advance')
})

test('Use the last click for defense and all three clicks next turn for an unadvanced agenda', () => {
  const { g, act, nextTurn } = table({ boomerang: 2, sure_gamble: 6 })
  rez(g, 'palisade', 'hq')
  rez(g, 'palisade', 'rd')
  const wall = rez(g, 'palisade', 'new')
  const first = put(g, 'project_ingatan', wall.server)
  add(g, 'project_ingatan')
  const layer = add(g, 'palisade')
  g.corp.credits = 12
  g.corp.clicks = 1
  const defend = act()
  assert.equal(defend.id, layer.id)
  assert.equal(defend.server, wall.server)
  assert.ok(!first.counters.advancement)
  nextTurn()
  for (let i = 0; i < 3; i++) assert.equal(act().kind, 'advance')
  assert.equal(g.corp.clicks, 0)
  assert.equal(act().kind, 'score')
})

test('Keep the counter hidden when the next agenda can score just as soon from HQ', () => {
  const { g, pick } = table()
  const wall = rez(g, 'palisade', 'new')
  put(g, 'project_ingatan', wall.server)
  add(g, 'project_ingatan')
  g.corp.credits = 18
  g.corp.clicks = 1
  g.corp.extraPoints = g.goal - 4
  g.check()
  assert.equal(pick().kind, 'advance')
  add(g, 'nanomanagement')
  assert.notEqual(pick().kind, 'advance')
})

test('An emptied Botulus will open the remote again unless the Corp adds another layer', () => {
  const { g, pick, act } = table({ botulus: 1, sure_gamble: 3 })
  const wall = rez(g, 'palisade', 'new')
  const tool = put(g, 'botulus')
  tool.counters.virus = 0
  assert.equal(tool.host, wall)
  const agenda = add(g, 'project_ingatan')
  assert.notEqual(pick().card, agenda.uid)
  const spare = add(g, 'palisade')
  assert.equal(pick().card, spare.uid)
  act()
  assert.equal(pick().server, spare.server)
  assert.equal(pick().card, agenda.uid)
})

test('Collect exposed Regolith credits while keeping the next Nanomanagement score in HQ', () => {
  const { g, act, nextTurn } = table()
  rez(g, 'palisade', 'hq')
  rez(g, 'palisade', 'new')
  const mine = rez(g, 'regolith_mining_license', 'new')
  const target = add(g, 'superconducting_hub')
  add(g, 'nanomanagement')
  g.corp.credits = 5
  for (let i = 0; i < 3; i++) assert.equal(act().card, mine.uid)
  nextTurn()
  assert.equal(act().id, target.card.id)
  assert.equal(act().id, 'nanomanagement')
  for (let i = 0; i < 3; i++) assert.equal(act().kind, 'advance')
  assert.equal(act().kind, 'score')
})

test('Hold a winning three-advance agenda in guarded HQ and expend Slash and Burn next turn', () => {
  const { g, pick, act, nextTurn } = table()
  rez(g, 'palisade', 'hq')
  rez(g, 'palisade', 'new')
  g.corp.extraPoints = g.goal - 2
  g.check()
  const target = add(g, 'off_the_books')
  const tool = add(g, 'slash_and_burn_agriculture')
  g.corp.clicks = 1
  assert.equal(act().kind, 'credit')
  nextTurn()
  assert.equal(pick().card, target.uid)
  act()
  assert.equal(pick().card, tool.uid)
  assert.equal(act().kind, 'expend')
  assert.equal(target.counters.advancement, 2)
  assert.equal(act().kind, 'advance')
  assert.throws(act, () => g.winner === 'corp')
})

test('Keep the promised credit for a three-click score after the Runner forces the rez', () => {
  for (const extra of ['none', 'hedge_fund', 'seamless_launch']) {
    const { g, act, nextTurn } = table()
    const wall = put(g, 'palisade', 'new')
    put(g, 'project_ingatan', wall.server)
    add(g, 'manegarm_skunkworks')
    if (extra !== 'none') add(g, extra)
    g.corp.credits = 5
    g.corp.clicks = 1
    const a = act()
    if (extra === 'none') assert.equal(a.kind, 'credit')
    if (extra === 'hedge_fund') assert.equal(a.id, extra)
    if (extra === 'seamless_launch') assert.equal(a.id, 'manegarm_skunkworks')
    play(g.rez(wall))
    nextTurn()
    for (let i = 0; i < 5 && !g.corp.points; i++) act()
    assert.equal(g.corp.points, 2)
  }
})

test('When an older agenda cannot score, restore the bank without revealing the first counter', () => {
  const { g, act, nextTurn } = table()
  const wall = rez(g, 'palisade', 'new')
  const agenda = put(g, 'project_ingatan', wall.server)
  put(g, 'manegarm_skunkworks', wall.server)
  nextTurn()
  g.corp.credits = 2
  for (let i = 0; i < 3; i++) assert.equal(act().kind, 'credit')
  assert.equal(agenda.counters.advancement ?? 0, 0)
  nextTurn()
  for (let i = 0; i < 4; i++) act()
  assert.equal(g.corp.points, 2)
})

test('Against Arissana, keep Ingatan in HQ and budget for Nanomanagement on turn two', () => {
  const c = library['adv-hb'], r = library['adv-shaper']
  const g = new Match('protected or accelerated', c, r)
  for (const f of [...g.corp.hand]) g.move(f, 'deck')
  for (const id of ['spin_doctor', 'palisade', 'bran_1_0', 'manegarm_skunkworks', 'project_ingatan', 'nanomanagement'])
    g.move(g.corp.deck.find(f => f.id === id)!, 'hand')
  g.active = 'corp'
  g.turn = 1
  g.serial = 1
  g.corp.clicks = 3
  const pilot = hardPilot(g, 'corp', r.cards)
  play(g['actionPhase']('corp', g.corp), pilot)
  assert.equal(g.project('corp').servers.find(s => s.id === 'hq')!.ice[0]?.id, 'palisade')
  assert.equal(g.corp.credits, 7)
  assert.ok(g.corp.hand.some(f => f.id === 'project_ingatan'))
  g.turn++
  g.serial += 2
  g.corp.clicks = 3
  play(g['actionPhase']('corp', g.corp), pilot)
  assert.equal(g.corp.points, 2)
  assert.ok(g.corp.discard.some(f => f.id === 'nanomanagement'))
})
