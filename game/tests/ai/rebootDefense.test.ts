import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { serverDefense } from '../../ai/corp/defense.ts'
import { historicalAbility, historicalRez, historicalUpgrade } from '../../ai/corp/historical.ts'
import { breakCost, bypassBlocked, iceFee } from '../../ai/encounters.ts'
import { findScoringLine, defaultServer } from '../../ai/corp/scoring.ts'
import { lethalTagDamage } from '../../ai/corp/tactics.ts'
import { startIncome } from '../../ai/corp/turnAssets.ts'
import { observeCards } from '../../ai/revealed.ts'
import { rank } from '../../ai/policy.ts'
import { run as attack } from '../../ai/runner/runs.ts'
import { paySteal } from '../../ai/runner/targets.ts'
import { add, fixture, play, put, rez, run, use } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

function board(g: ReturnType<typeof fixture>) {
  const v = decisionView(g, { side: g.active, phase: 'action', options: g['clickActions'](g.active) })
  return context(v, 'hard', {}, {})
}

test('Gandiva holds two-point agendas for a turn even when Biotic can finish the advances', () => {
  const g = fixture('reboot_gandiva_therapeutics_tailored_security')
  g.active = 'corp'
  add(g, 'biotic_labor')
  const target = add(g, 'project_vitruvius')
  const single = add(g, 'hostile_takeover')
  const x = board(g)
  assert.ok(findScoringLine(x, defaultServer, x.face(single.uid)!, true))
  assert.ok(!findScoringLine(x, defaultServer, x.face(target.uid)!, true))
  play(g.install(target, 'new'))
  g.serial++
  const next = board(g)
  assert.equal(next.face(target.uid)!.advancement, 2)
  assert.ok(findScoringLine(next, next.server(target.server)!, next.face(target.uid)!, false))
})

test('Keep a grip before Echo flips and stop promising flatlines on its reverse face', () => {
  const g = fixture('reboot_echo_memvaults_reality_reimagined')
  add(g, 'corroder')
  g.runner.clicks = 1
  assert.equal(rank(board(g))!.action.kind, 'draw')
  add(g, 'sure_gamble')
  play(g.emit('turnEnd'))
  g.active = 'corp'
  g.runner.tags = 1
  const card = add(g, 'scorched_earth')
  const x = board(g)
  assert.equal(lethalTagDamage(x, x.face(card.uid)!, 'now'), false)
  assert.ok(!rank(x)!.sequence?.includes(card.id))
  play(g.play(add(g, 'employee_strike')))
  const blanked = board(g)
  assert.ok(lethalTagDamage(blanked, blanked.face(card.uid)!, 'now'))
})

test('Prefer a discounted hosted campaign and count only money that reaches the pool', () => {
  const g = fixture('reboot_iris_capital_trading_tomorrow')
  g.active = 'corp'
  g.corp.clicks = 1
  const host = rez(g, 'reboot_consolidation', 'hq')
  const campaign = add(g, 'reboot_engagement_metrics')
  const pick = rank(board(g))!.action
  assert.equal(pick.server, 'host/' + host.uid)
  play(g.install(campaign, pick.server))
  play(g.rez(campaign))
  const cdo = rez(g, 'reboot_cdo_portfolio', 'new')
  rez(g, 'reboot_nootropics_campaign', 'new')
  assert.equal(startIncome(board(g)), 2)
  cdo.counters.credit = 1
  add(g, 'hedge_fund')
  assert.equal(startIncome(board(g)), 4)
  add(g, 'sure_gamble')
  assert.equal(startIncome(board(g)), 3)
})

test('The Sisters rescues an agenda when the Runner reaches it', () => {
  const g = fixture()
  const shield = rez(g, 'reboot_the_sisters', 'new')
  const target = put(g, 'project_vitruvius', shield.server)
  run(g, undefined, shield.server)
  play(g.emit('success'), hardPilot(g, 'corp'))
  assert.equal(g.corp.deck[0], target)
})

test('Initiation fees need pool credits, while bad publicity can pay Rasmin after passing ice', () => {
  const g = fixture()
  g.corp.badPub = 3
  g.runner.credits = 3
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  put(g, 'corroder')
  rez(g, 'ice_wall', 'rd')
  rez(g, 'reboot_rasmin_bridger', 'rd')
  rez(g, 'reboot_kampala_city_grid', 'rd')
  const attackRD = () => {
    const x = board(g)
    return attack(x, x.server('rd')!).score
  }
  assert.ok(attackRD() <= -100)
  g.runner.credits++
  assert.ok(attackRD() > -100)
  g.active = 'corp'
  const x = board(g)
  const s = x.server('rd')!
  assert.equal(serverDefense(x, s, 0).toll, 1 + serverDefense(x, { ...s, root: [] }, 0).toll)
  g.active = 'runner'
  const ice = g.servers.find(f => f.id === 'rd')!.ice[0]
  run(g, ice, 'rd')
  play(g.emit('passIce', ice), hardPilot(g, 'runner'))
  assert.ok(!g.run!.ended)
  assert.equal(g.runner.credits, 3)
})

test('Do not die trashing installed Thistle or starting a run on Phlegethon', () => {
  const g = fixture()
  const thistle = rez(g, 'reboot_thistle', 'new')
  play(g.access(thistle), hardPilot(g, 'runner'))
  assert.equal(thistle.zone, 'installed')
  rez(g, 'reboot_phlegethon', 'rd')
  const x = board(g)
  assert.ok(attack(x, x.server('rd')!).score <= -100)
})

test('A visible Director Haas is a one-point target at the trash price', () => {
  const g = fixture()
  const asset = rez(g, 'reboot_director_haas', 'new')
  const route = () => {
    const x = board(g)
    return attack(x, x.server(asset.server)!)
  }
  g.runner.credits = asset.card.trash! - 1
  assert.ok(!route().prize)
  g.runner.credits++
  assert.equal(route().prize, 1)
  rez(g, 'reboot_oaktown_grid', asset.server)
  g.runner.credits += 3
  assert.ok(!route().prize)
  g.runner.credits++
  assert.equal(route().prize, 1)
  play(g.access(asset), hardPilot(g, 'runner'))
  assert.ok(g.runner.scored.includes(asset))
})

test('Recycling Plant replaces spare assets without exposing agendas or exhausting R&D', () => {
  const g = fixture()
  g.active = 'corp'
  rez(g, 'reboot_recycling_plant', 'new')
  const target = add(g, 'project_vitruvius')
  const spare = add(g, 'reboot_recycling_plant')
  const cash = g.corp.credits
  play(g.emit('turnStart'), hardPilot(g, 'corp'))
  assert.ok(g.corp.discard.includes(spare))
  assert.ok(g.corp.hand.includes(target))
  assert.equal(g.corp.credits, cash + 1)
  add(g, 'reboot_recycling_plant')
  g.corp.deck.length = 1
  play(g.emit('turnStart'), hardPilot(g, 'corp'))
  assert.equal(g.corp.deck.length, 1)
})

test('Security Subcontract can fund a turn without losing the ice over R&D', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 1
  const cash = rez(g, 'reboot_security_subcontract', 'new')
  const wall = rez(g, 'ice_wall', 'rd')
  const spare = rez(g, 'ice_wall', 'new')
  g.corp.credits = 0
  assert.equal(rank(board(g))!.action.card, cash.uid)
  use(g, cash, 'action', hardPilot(g, 'corp'))
  assert.equal(g.corp.credits, 6)
  assert.ok(g.corp.discard.includes(spare))
  assert.equal(wall.zone, 'installed')
})

test('A steal from Archives counts toward the original limit but not the Reboot limit', () => {
  for (const reboot of [false, true]) {
    const g = fixture((reboot ? 'reboot_' : '') + 'haarpsichord_studios_entertainment_unleashed')
    const first = add(g, 'project_vitruvius', 'discard')
    play(g.makeRun('archives'), hardPilot(g, 'runner'))
    assert.ok(g.runner.scored.includes(first))
    const x = board(g)
    for (const server of ['archives', 'hq'])
      assert.equal(!!paySteal(x, { credits: 0, runCredits: 0, clicks: 0, hand: 0, afterRun: 0 },
        'project_atlas', 0, x.server(server)), reboot)
  }
})

test('Reboot Haarpsichord stops a second ordinary steal but Archives is exempt', () => {
  const g = fixture('reboot_haarpsichord_studios_entertainment_unleashed')
  const target = add(g, 'project_vitruvius')
  const canTake = (site: string) => {
    const x = board(g)
    return !!paySteal(x, { credits: 0, runCredits: 0, clicks: 0, hand: 0, afterRun: 0 },
      target.id, 0, x.server(site))
  }
  assert.ok(canTake('hq'))
  play(g.access(target), hardPilot(g, 'runner'))
  assert.ok(!canTake('rd'))
  assert.ok(canTake('archives'))
})

test('Reboot Self-destruct has a four-net trace before access', () => {
  const g = fixture()
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  const blast = rez(g, 'reboot_self_destruct', 'new')
  put(g, 'project_vitruvius', blast.server)
  g.corp.credits = 20
  g.runner.credits = 12
  const x = board(g)
  assert.ok(attack(x, x.server(blast.server)!).score <= -100)
  run(g, undefined, blast.server)
  const v = decisionView(g, { side: 'corp', phase: 'action', options: g['clickActions']('corp') })
  const corp = context(v, 'hard', {}, {})
  assert.ok(historicalAbility(corp, v.actions[0], corp.face(blast.uid)!)!.score >= 80)
  assert.throws(() => use(g, blast, 'action', d => hardPilot(g, d.side)(d)), () => g.winCondition === 'flatline')
})

test('Take News Team tags when they can be cleared, but give up a point before a lethal response', () => {
  const g = fixture()
  play(g.access(add(g, 'reboot_news_team')), hardPilot(g, 'runner'))
  assert.equal(g.runner.tags, 2)
  g.runner.tags = 0
  g.runner.clicks = 0
  const penalty = add(g, 'reboot_news_team')
  play(g.access(penalty), hardPilot(g, 'runner', { scorched_earth: 2 }))
  assert.equal(g.runner.tags, 0)
  assert.ok(g.runner.scored.includes(penalty))
})

test('Two discounted ice draw on a single recurring rez pool', () => {
  const g = fixture()
  g.active = 'corp'
  rez(g, 'reboot_akitaro_watanabe', 'rd')
  const funding = rez(g, 'reboot_dedicated_server', 'new')
  for (let i = 0; i < 2; i++) put(g, 'eli_1_0', 'rd')
  const price = () => {
    const x = board(g), s = x.server('rd')!
    assert.equal(iceFee(x, s.ice[0], s), 1)
    return serverDefense(x, s, 10).paid
  }
  assert.equal(price(), 0)
  funding.counters.credit = 1
  assert.equal(price(), 1)
})

test('A grid affects only the ice it protects and prices breaker activations individually', () => {
  const g = fixture()
  const tool = put(g, 'corroder')
  for (const s of ['rd', 'hq']) rez(g, 'eli_1_0', s)
  rez(g, 'reboot_midway_station_grid', 'rd')
  rez(g, 'reboot_underway_grid', 'hq')
  const x = board(g), rd = x.server('rd')!, hq = x.server('hq')!
  const price = (s: typeof rd) => breakCost(x, x.face(tool.uid)!, s.ice[0], s)
  assert.equal(price(rd), price(hq) + 2)
  assert.ok(!bypassBlocked(rd.ice[0], rd))
  assert.ok(bypassBlocked(hq.ice[0], hq))
})

test('Install Tyr’s Hand with a bioroid and keep it unrezzed when that ice is gone', () => {
  const g = fixture()
  g.active = 'corp'
  const support = add(g, 'reboot_tyrs_hand')
  const ice = put(g, 'eli_1_0', 'rd')
  put(g, 'ice_wall', 'hq')
  const x = board(g), f = x.face(support.uid)!
  assert.ok(historicalUpgrade(x, x.server('rd')!, f)!.score > 0)
  assert.ok(historicalUpgrade(x, x.server('hq')!, f)!.score < 0)
  play(g.install(support, 'rd'))
  play(g.trash(ice))
  run(g, undefined, 'rd')
  const after = board(g)
  assert.ok(historicalRez(after, after.face(support.uid)!)!.score < 0)
})

test('A rezzed Franchise City can win on access before the Runner takes the points', () => {
  const g = fixture()
  const asset = rez(g, 'reboot_franchise_city', 'new')
  const x = board(g)
  const threat = { ...x, v: { ...x.v, corp: { ...x.v.corp, points: x.v.corp.goal - 1 } } }
  const site = x.server(asset.server)!
  assert.ok(attack(threat, site).score > attack(x, site).score + 15)
  assert.ok(attack(threat, x.server('rd')!).score <= -100)
})

test('Open empty HQ to unlock an advanced remote before trying to breach it', () => {
  const g = fixture()
  const lock = rez(g, 'reboot_off_the_grid', 'new')
  const agenda = put(g, 'project_vitruvius', lock.server)
  agenda.counters.advancement = 2
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  const x = board(g)
  assert.ok(attack(x, x.server(agenda.server)!).score <= -100)
  assert.ok(attack(x, x.server('hq')!).score > attack(x, x.server('rd')!).score)
})

test('Tori changes a single net hit to core but keeps a lethal two-net hit', () => {
  for (const damage of [1, 2]) {
    const g = fixture()
    add(g, 'sure_gamble')
    const ice = rez(g, 'ice_wall', 'rd')
    rez(g, 'reboot_tori_hanzo', 'rd')
    run(g, ice)
    const deal = () => play(g.damage(damage, 'net', ice), hardPilot(g, 'corp'))
    if (damage === 2) assert.throws(deal, () => g.winCondition === 'flatline')
    else {
      deal()
      assert.equal(g.runner.core, 1)
    }
  }
})

test('A paid denial on access blocks that title for this turn, without blocking other prizes', () => {
  const g = fixture()
  const denied = add(g, 'reboot_plausible_deniability', 'deck')
  g.corp.deck = [denied, ...g.corp.deck.filter(t => t !== denied)]
  const budget = { credits: 5, runCredits: 0, clicks: 3, hand: 4, afterRun: 0 }
  const canTake = (id: string) => {
    const x = board(g)
    return !!paySteal(x, budget, id, 0, x.server('rd'))
  }
  assert.ok(canTake(denied.id))
  play(g.makeRun('rd'), hardPilot(g, 'corp'))
  assert.equal(denied.zone, 'deck')
  assert.ok(!canTake(denied.id))
  assert.ok(canTake('project_vitruvius'))
  const v = board(g).v, memory = {}
  observeCards(v, memory)
  const clipped = context({ ...v, events: [] }, 'hard', memory, {})
  assert.ok(!paySteal(clipped, budget, denied.id, 0, clipped.server('rd')))
  play(g['startTurn']())
  assert.ok(canTake(denied.id))
  play(g.makeRun('rd'), hardPilot(g, 'runner'))
  assert.ok(g.runner.scored.includes(denied))
})
