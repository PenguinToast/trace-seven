import { cards } from '../../catalog.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { cardAbilities } from '../../engine/actions.ts'
import { decide } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { ambushBuffer, exposedAgenda, tagDamage } from '../../ai/runner/targets.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('One remaining click can switch off Boom even when the Runner cannot clear both tags', () => {
  const g = fixture()
  g.runner.tags = 2
  g.runner.clicks = 1
  g.runner.credits = 2
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [...g['basics']('runner')] })
  const list = { boom: 1 }
  const x = context(v, 'hard', {}, list)
  assert.equal(tagDamage(x, 1), 0)
  assert.equal(tagDamage(x, 2), 7)
  assert.equal(decide(v, 'hard', {}, list).action.kind, 'remove-tag')
})

test('A paid SEA trace enables two Scorched Earths on a single tag, unless visible armor covers the second hit', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  const armor = put(g, 'plascrete_carapace')
  g.active = 'corp'
  g.flags.lastSuccess = 1
  g.corp.clicks = 3
  g.corp.credits = 11
  g.runner.credits = 5
  add(g, 'sea_source')
  add(g, 'scorched_earth')
  add(g, 'scorched_earth')
  const next = () => {
    const options = g['basics']('corp')
    const v = decisionView(g, { side: 'corp', phase: 'action', options })
    const { action } = decide(v, 'hard', {}, {})
    return options[v.actions.indexOf(action)]
  }
  assert.notEqual(next().id, 'sea_source')
  armor.counters.power = 2
  for (const id of ['sea_source', 'scorched_earth']) {
    const action = next()
    assert.equal(action.id, id)
    play(action.exec!(), d => hardPilot(g, d.side, {})(d))
  }
  const finish = next()
  assert.equal(finish.id, 'scorched_earth')
  assert.throws(() => play(finish.exec!(), hardPilot(g, 'runner', {})), () => g.winner === 'corp')
})

test('The grip cost of Obokata comes before victory, Personal Evolution fires only on a nonwinning steal', () => {
  const g = fixture('jinteki_personal_evolution')
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  const agenda = add(g, 'obokata_protocol')
  const list = { obokata_protocol: 1 }
  play(g.access(agenda), hardPilot(g, 'runner', list))
  assert.equal(agenda.zone, 'hand')
  g.runner.extraPoints = 4
  g.check()
  assert.throws(() => play(g.access(agenda), hardPilot(g, 'runner', list)), () => g.winner === 'runner')
  assert.equal(g.runner.hand.length, 0)
})

test('Junebug scales twice per advancement and a known agenda pays only its own server’s Red Herrings', () => {
  const g = fixture()
  const trap = put(g, 'project_junebug', 'new')
  trap.counters.advancement = 3
  const site = put(g, 'napd_contract', 'new')
  rez(g, 'red_herrings', site.server)
  const x = context(g.project('runner'), 'hard', { knownRoots: { [site.uid]: site.id } },
    { project_junebug: 1, napd_contract: 2, red_herrings: 1 })
  assert.equal(ambushBuffer(x, x.server(trap.server)), 6)
  const budget = { credits: 4, runCredits: 0, afterRun: 0, clicks: 2, hand: 5 }
  assert.equal(exposedAgenda(x, x.server(site.server)!, { id: site.id, uid: site.uid }, budget), undefined)
  assert.equal(exposedAgenda(x, x.server('hq')!, { id: site.id, uid: site.uid }, budget)?.prize, 2)
})

test('The Runner uses armor before discarding their whole grip to Citadel Sanctuary', () => {
  const g = fixture()
  const citadel = put(g, 'citadel_sanctuary')
  put(g, 'plascrete_carapace')
  add(g, 'sure_gamble')
  g.active = 'corp'
  play(g.damage(4, 'meat', add(g, 'scorched_earth')), hardPilot(g, 'runner', {}))
  assert.equal(g.runner.hand.length, 1)
  assert.equal(citadel.zone, 'installed')
})

test('Film Critic avoids an unaffordable agenda cost but never delays an affordable winning steal', () => {
  const g = fixture()
  const critic = put(g, 'film_critic')
  const answer = hardPilot(g, 'runner', { napd_contract: 2 })
  g.runner.credits = 3
  const expensive = add(g, 'napd_contract')
  play(g.access(expensive), answer)
  assert.equal(expensive.host, critic)
  const options = [...g['basics']('runner'), ...cardAbilities(g, 'runner', { phase: 'action', rez: true, score: true })]
  const collect = options[answer({ side: 'runner', phase: 'action', options })]
  assert.equal(collect.id, critic.id)
  play(collect.exec!(), answer)
  g.runner.extraPoints = 2
  g.runner.credits = 4
  g.check()
  assert.throws(() => play(g.access(add(g, 'napd_contract')), answer), () => g.winner === 'runner')
})

test('Hard breaks up a repeatable fast-advance server the turn it can afford the trash', () => {
  const g = fixture('nbn_controlling_the_message')
  const grid = rez(g, 'sansan_city_grid', 'new')
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  g.runner.credits = 6
  g.runner.clicks = 1
  const answer = hardPilot(g, 'runner', { sansan_city_grid: 3, project_beale: 3 })
  const options = [...g['basics']('runner')]
  const action = options[answer({ side: 'runner', phase: 'action', options })]
  assert.equal(action.server, grid.server)
  play(action.exec!(), answer)
  assert.equal(grid.zone, 'discard')
})

test('Fund a scoring remote when the alternatives are a steal or a removable discount', () => {
  for (const [id, revealed] of [['reboot_sansan_city_grid', false], ['sansan_city_grid', true]] as const) {
    const g = fixture('nbn_controlling_the_message')
    const grid = (revealed ? rez : put)(g, id, 'new')
    for (let i = 0; i < 4; i++) add(g, 'diesel')
    g.runner.credits = cards[id].trash! - 1
    g.runner.clicks = 2
    const list = { [id]: 3, project_beale: 3 }
    const answer = hardPilot(g, 'runner', list)
    const next = () => {
      const options = [...g['basics']('runner')]
      return options[answer({ side: 'runner', phase: 'action', options })]
    }
    const credit = next()
    assert.equal(credit.kind, 'credit')
    play(credit.exec!(), answer)
    const attack = next()
    assert.equal(attack.server, grid.server)
    play(attack.exec!(), answer)
    assert.equal(grid.zone, 'discard')
  }
})

test('Leave enough credits for a plausible advanced steal after paying for ice', () => {
  for (const [id, fee, clicks] of [['napd_contract', 4, 0], ['reboot_napd_contract', 3, 0], ['ikawah_project', 2, 1]] as const) {
    const g = fixture('nbn_controlling_the_message')
    const prize = put(g, id, 'new')
    prize.counters.advancement = cards[id].advancement! - 3
    rez(g, 'ice_wall', prize.server!)
    put(g, 'corroder')
    for (let i = 0; i < 4; i++) add(g, 'diesel')
    g.runner.credits = fee
    g.runner.clicks = 2 + clicks
    const answer = hardPilot(g, 'runner', { [id]: 3, project_beale: 3, ice_wall: 3 })
    const next = () => {
      const options = [...g['basics']('runner')]
      return options[answer({ side: 'runner', phase: 'action', options })]
    }
    const credit = next()
    assert.equal(credit.kind, 'credit')
    play(credit.exec!(), answer)
    const attack = next()
    assert.equal(attack.server, prize.server)
    play(attack.exec!(), answer)
    assert.ok(g.runner.scored.includes(prize))
  }
})

test('Click through the last bioroid to keep the credits for a priced steal', () => {
  const g = fixture('nbn_controlling_the_message')
  const prize = put(g, 'reboot_napd_contract', 'new')
  prize.counters.advancement = 1
  rez(g, 'eli_1_0', prize.server!)
  put(g, 'corroder')
  for (let i = 0; i < 4; i++) add(g, 'diesel')
  g.runner.credits = 4
  g.runner.clicks = 3
  const answer = hardPilot(g, 'runner', { reboot_napd_contract: 3, project_beale: 3, eli_1_0: 3 })
  const options = [...g['basics']('runner')]
  const attack = options[answer({ side: 'runner', phase: 'action', options })]
  assert.equal(attack.server, prize.server)
  play(attack.exec!(), answer)
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.clicks, 0)
})

test('Compare bioroid clicks through the inner ice and keep the credits for damage and a steal', () => {
  const g = fixture()
  const prize = put(g, 'reboot_fetal_ai', 'new')
  prize.counters.advancement = 1
  rez(g, 'pup', prize.server!)
  rez(g, 'eli_1_0', prize.server!)
  put(g, 'corroder')
  for (let i = 0; i < 2; i++) add(g, 'sure_gamble')
  g.runner.credits = 4
  g.runner.clicks = 3
  const answer = hardPilot(g, 'runner', { reboot_fetal_ai: 3, eli_1_0: 3, pup: 2 })
  const options = [...g['basics']('runner')]
  const attack = options[answer({ side: 'runner', phase: 'action', options })]
  assert.equal(attack.server, prize.server)
  play(attack.exec!(), answer)
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.credits, 0)
  assert.equal(g.runner.clicks, 0)
})

test('Save clicks for a deeper stop when using them outside would strand the run', () => {
  const g = fixture()
  const prize = put(g, 'project_atlas', 'new')
  prize.counters.advancement = 1
  rez(g, 'turing', prize.server!)
  rez(g, 'eli_1_0', prize.server!)
  put(g, 'corroder')
  g.runner.credits = 4
  g.runner.clicks = 3
  const answer = hardPilot(g, 'runner', { project_atlas: 1, reboot_napd_contract: 3, eli_1_0: 2, turing: 1 })
  play(g.makeRun(prize.server!), answer)
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.credits, 0)
})

test('Keep the steal fee through a blind central breach without sacrificing a required click', () => {
  for (const [id, cash, remaining] of [
    ['napd_contract', 4, 0], ['ikawah_project', 6, 1],
  ] as const) {
    const g = fixture()
    const prize = add(g, id)
    rez(g, 'eli_1_0', 'hq')
    put(g, 'corroder')
    g.runner.credits = cash
    g.runner.clicks = 2
    const answer = hardPilot(g, 'runner', { [id]: 2, eli_1_0: 3, hedge_fund: 3 })
    play(g.makeRun('hq'), answer)
    assert.ok(g.runner.scored.includes(prize))
    assert.equal(g.runner.credits, 0)
    assert.equal(g.runner.clicks, remaining)
  }
})

test('A revealed prize is worth saving temporary run credits for, even with no cash to preserve', () => {
  const g = fixture()
  const prize = add(g, 'napd_contract', 'deck')
  g.corp.deck = [prize, ...g.corp.deck.filter(t => t !== prize)]
  put(g, 'corroder')
  const answer = hardPilot(g, 'runner', { napd_contract: 1, eli_1_0: 3, hedge_fund: 3 })
  g.runner.credits = 0
  play(g.makeRun('rd'), answer)
  assert.equal(prize.zone, 'deck')
  rez(g, 'eli_1_0', 'rd')
  g.corp.badPub = 4
  g.runner.clicks = 2
  play(g.makeRun('rd'), answer)
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.clicks, 0)
})
