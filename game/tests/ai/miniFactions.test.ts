import assert from 'node:assert/strict'
import test from 'node:test'
import { breakPool, spend } from '../../ai/breakDiscounts.ts'
import { bioroidClicks, serverDefense } from '../../ai/corp/defense.ts'
import { context } from '../../ai/context.ts'
import { openIce, planBreak } from '../../ai/encounters.ts'
import { rank } from '../../ai/policy.ts'
import { add, fixture, play, put, rez, run, use } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('Apex offers a spare install and keeps the only Apocalypse and breaker', () => {
  const g = fixture(undefined, 'apex_invasive_predator')
  add(g, 'apocalypse')
  add(g, 'endless_hunger')
  const spare = add(g, 'reboot')
  play(g.emit('turnStart'), hardPilot(g, 'runner'))
  assert.equal(spare.zone, 'installed')
  play(g.emit('turnStart'), hardPilot(g, 'runner'))
  assert.equal(g.runner.hand.length, 2)
})

test('Endless Hunger budgets facedown cards without activating them or revealing their faces', () => {
  const g = fixture(undefined, 'apex_invasive_predator', true)
  const hunger = put(g, 'endless_hunger')
  const fodder = add(g, 'faust')
  play(g.installFacedown([fodder], g.runner.identity))
  rez(g, 'ice_wall')
  const wall = rez(g, 'ice_wall')
  const v = g.project('runner'), x = context(v, 'hard', {})
  assert.equal(v.rig.find(t => t.id === 'faust')!.facedown, true)
  for (const side of ['corp', 'spectator'] as const)
    assert.equal(g.project(side).rig.some(t => t.id === 'faust'), false)
  assert.deepEqual(x.breakers.map(t => t.id), ['endless_hunger'])
  const hq = x.server('hq')!, pool = breakPool(x)
  const first = planBreak(x, hq.ice[1], hq, '', pool)
  assert.equal(first.cost, 0)
  spend(pool, first.used)
  assert.equal(planBreak(x, hq.ice[0], hq, '', pool).cost, Infinity)
  const r = run(g, wall)
  r.phase = 'encounter-ice'
  use(g, hunger, 'encounter-ice', hardPilot(g, 'runner'))
  assert.equal(fodder.zone, 'discard')
  assert.equal(hunger.zone, 'installed')
  assert.equal(r.subs[0].broken, true)
})

test('Apex finishes the sweep in empty Archives when a worthwhile Apocalypse is funded', () => {
  const g = fixture(undefined, 'apex_invasive_predator')
  put(g, 'pad_campaign', 'new')
  rez(g, 'ice_wall', 'hq')
  rez(g, 'ice_wall', 'rd')
  add(g, 'apocalypse')
  add(g, 'harbinger')
  g.flags['success:hq'] = g.flags['success:rd'] = 1
  g.runner.clicks = 2
  g.runner.credits = 3
  function pick() {
    const v = decisionView(g, { phase: 'action', side: 'runner', options: [...g['basics']('runner')] })
    return rank(context({ ...v, decklist: { apocalypse: 3 } }, 'hard', {}, { hedge_fund: 8 }))!.action
  }
  assert.equal(pick().server, 'archives')
  g.flags['success:archives'] = 1
  g.runner.clicks = 1
  assert.equal(pick().id, 'apocalypse')
})

test('Adam can reserve two clicks for one stop but not a second protected layer', () => {
  const g = fixture(undefined, 'adam_compulsive_hacker')
  put(g, 'always_be_running')
  rez(g, 'ice_wall')
  const x = context(g.project('runner'), 'hard', {})
  const hq = x.server('hq')!, ice = hq.ice[0], pool = breakPool(x)
  assert.equal(openIce(x, ice, hq, 1, 10, pool), undefined)
  assert.equal(openIce(x, ice, hq, 4, 10, pool)?.clicks, 2)
  assert.equal(openIce(x, ice, hq, 2, 10, pool), undefined)
  g.active = 'corp'
  function contest() {
    const defense = context(g.project('corp'), 'hard', {})
    return serverDefense(defense, defense.server('hq')!, 10)
  }
  assert.equal(contest().stop, false)
  rez(g, 'ice_wall')
  assert.equal(contest().stop, true)
})

test('Nexus forecasts the trace with link and Power Tap, once, respecting Guard', () => {
  const g = fixture(undefined, 'sunny_lebeau_security_specialist')
  put(g, 'security_nexus')
  put(g, 'power_tap')
  rez(g, 'ice_wall')
  rez(g, 'guard')
  g.corp.credits = 4
  const x = context(g.project('runner'), 'hard', {})
  const hq = x.server('hq')!, [wall, guard] = hq.ice, pool = breakPool(x)
  assert.equal(openIce(x, guard, hq, 3, 5, pool), undefined)
  assert.equal(openIce(x, wall, hq, 3, 4, pool), undefined)
  assert.equal(openIce(x, wall, hq, 3, 5, pool)?.cost, 1)
  assert.equal(openIce(x, wall, hq, 3, 5, pool), undefined)
})

test('A facedown card is not a program for a Simulchip sacrifice on either seat', () => {
  const g = fixture(undefined, 'apex_invasive_predator', true)
  play(g.installFacedown([add(g, 'faust')], g.runner.identity))
  put(g, 'simulchip')
  add(g, 'corroder', 'discard')
  rez(g, 'eli_1_0', 'rd')
  rez(g, 'ice_wall', 'hq')
  for (const side of ['corp', 'runner'] as const) {
    const x = context(g.project(side), 'hard', {})
    const site = x.server('hq')!
    assert.ok(!openIce(x, site.ice[0], site, 1, 12)?.install)
    const rd = x.server('rd')!
    assert.equal(bioroidClicks(x, rd, rd.ice[0], 12)?.single, 2)
  }
})

test('A compulsory run can spend two clicks for a fresh double access through known ice', () => {
  // The event presents its server menu only after leaving the grip.
  for (const event of [false, true]) {
    const g = fixture(undefined, 'reboot_adam_compulsive_hacker')
    put(g, 'always_be_running')
    put(g, 'neutralize_all_threats')
    rez(g, 'ice_wall', 'hq')
    rez(g, 'enigma', 'rd')
    put(g, 'gordian_blade')
    add(g, 'hedge_fund')
    const agenda = add(g, 'project_atlas')
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    add(g, event ? 'dirty_laundry' : 'sure_gamble')
    const options = g['clickActions']('runner')
    const pilot = hardPilot(g, 'runner', { ice_wall: 3, enigma: 1, project_atlas: 3, hedge_fund: 3 })
    const choice = options[pilot({ side: 'runner', phase: 'action', options })]
    if (event) assert.equal(choice.id, 'dirty_laundry')
    else assert.equal(choice.server, 'hq')
    play(choice.exec!(), pilot)
    assert.equal(g.runner.clicks, 1)
    assert.ok(g.runner.scored.includes(agenda))
  }
})

test('A once-a-turn click break saves the clicks when a second plain stop blocks access', () => {
  const g = fixture(undefined, 'reboot_adam_compulsive_hacker')
  put(g, 'always_be_running')
  put(g, 'neutralize_all_threats')
  rez(g, 'ice_wall', 'hq')
  rez(g, 'ice_wall', 'hq')
  add(g, 'hedge_fund')
  add(g, 'project_atlas')
  play(g.makeRun('hq'), hardPilot(g, 'runner', { ice_wall: 3, project_atlas: 3 }))
  assert.equal(g.runner.clicks, 4)
})

test('A cheaper printed click break keeps the once-a-turn tool available', () => {
  const g = fixture(undefined, 'reboot_adam_compulsive_hacker')
  put(g, 'always_be_running')
  rez(g, 'eli_1_0', 'hq')
  const agenda = add(g, 'project_atlas')
  play(g.makeRun('hq'), hardPilot(g, 'runner', { eli_1_0: 3, project_atlas: 3 }))
  assert.equal(g.runner.clicks, 2)
  assert.ok(g.runner.scored.includes(agenda))
})

function lastClick(g: ReturnType<typeof fixture>, kinds: string[]) {
  g.flags.actions = 1
  g.runner.clicks = 1
  g.runner.credits = 12
  const options = [...g['basics']('runner')].filter(t => kinds.includes(t.kind))
  const v = decisionView(g, { phase: 'action', side: 'runner', options })
  return rank(context(v, 'hard', {}, { hedge_fund: 8 }))!.action
}

test('Adam leaves a slot for Safety First but draws when the directive is blanked', () => {
  const g = fixture(undefined, 'adam_compulsive_hacker')
  const draw = put(g, 'safety_first')
  add(g, 'corroder')
  add(g, 'mimic')
  assert.equal(lastClick(g, ['credit', 'draw']).kind, 'credit')
  draw.marks.muted = g.serial
  assert.equal(lastClick(g, ['credit', 'draw']).kind, 'draw')
})

test('Adam installs Grifter after a successful run and saves it when it would trash itself', () => {
  const g = fixture(undefined, 'adam_compulsive_hacker')
  put(g, 'always_be_running')
  add(g, 'reboot_grifter')
  assert.equal(lastClick(g, ['credit', 'play']).kind, 'credit')
  g.flags.success = 1
  assert.equal(lastClick(g, ['credit', 'play']).id, 'reboot_grifter')
})

test('An installed click break makes income from spent clicks valuable', () => {
  const g = fixture(undefined, 'reboot_adam_compulsive_hacker')
  const breaker = put(g, 'always_be_running')
  for (const id of ['datasucker', 'reboot_synaptic_remodulator', 'corroder', 'mimic']) add(g, id)
  assert.equal(lastClick(g, ['play']).id, 'reboot_synaptic_remodulator')
  play(g.trash(breaker))
  assert.equal(lastClick(g, ['play']).id, 'datasucker')
})

test('A successful run can inspect R&D and buy another run only for a winning top card', () => {
  for (const top of ['project_atlas', 'hedge_fund']) {
    const g = fixture(undefined, 'adam_compulsive_hacker')
    put(g, 'always_be_running')
    put(g, 'find_the_truth')
    put(g, 'neutralize_all_threats')
    add(g, 'hedge_fund')
    g.corp.deck.length = 0
    add(g, top === 'hedge_fund' ? 'project_atlas' : 'hedge_fund', 'deck')
    for (let i = 0; i < 4; i++) {
      add(g, 'hedge_fund', 'deck')
      add(g, 'disrupter')
    }
    add(g, top, 'deck')
    g.goal = 2
    g.runner.clicks = 2
    const pilot = hardPilot(g, 'runner', { project_atlas: 1, hedge_fund: 6 })
    const next = () => {
      const options = g['clickActions']('runner')
      return options[pilot({ side: 'runner', phase: 'action', options })]
    }
    const check = next()
    assert.equal(check.server, 'hq')
    play(check.exec!(), pilot)
    const follow = next()
    if (top === 'project_atlas') {
      assert.equal(follow.server, 'rd')
      assert.throws(() => play(follow.exec!(), pilot), () => g.winner === 'runner')
    } else assert.notEqual(follow.server, 'rd')
  }
})

test('A post-run payout makes a two-click break worthwhile but arrives too late to buy the agenda', () => {
  function attack(rebate: boolean) {
    const g = fixture(undefined, 'reboot_adam_compulsive_hacker')
    put(g, 'always_be_running')
    if (rebate) { add(g, 'surfer'); put(g, 'reboot_synaptic_remodulator') }
    rez(g, 'ice_wall', 'hq')
    const agenda = add(g, 'napd_contract')
    g.runner.credits = 2
    for (let i = 0; i < 2; i++) add(g, 'surfer')
    const list = { ice_wall: 2, project_atlas: 3, napd_contract: 3 }
    play(g.makeRun('hq'), hardPilot(g, 'runner', list))
    return { credits: g.runner.credits, clicks: g.runner.clicks, stolen: g.runner.scored.includes(agenda) }
  }
  assert.deepEqual(attack(false), { credits: 2, clicks: 4, stolen: false })
  assert.deepEqual(attack(true), { credits: 4, clicks: 2, stolen: false })
})
