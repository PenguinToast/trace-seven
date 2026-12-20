import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { observeCards } from '../../ai/revealed.ts'
import { eventChoice, eventValue } from '../../ai/runner/eventEffects.ts'
import { run } from '../../ai/runner/runs.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

function turn(g: ReturnType<typeof fixture>, list: Record<string, number>) {
  const options = g['clickActions']('runner')
  g['current'] = { side: 'runner', phase: 'action', options }
  const x = context(g.project('runner'), 'hard', {}, list)
  const pick = rank(x)!
  return { x, pick, play: () => play(options[x.v.actions.indexOf(pick.action)].exec!(), hardPilot(g, 'runner', list)) }
}

test('Several Reboot economy packages can pay the same winning steal without guessing a draw', () => {
  const list = { napd_contract: 3 }
  for (const [event, bank, clicks] of [
    ['reboot_market_disruption', 2, 2], ['reboot_bad_seed', 1, 2], ['reboot_blue_monday', 0, 3],
    ['reboot_stolen_contacts', 1, 4],
  ] as const) {
    const g = fixture()
    const prize = put(g, 'napd_contract', 'new')
    prize.faceup = true
    if (event === 'reboot_stolen_contacts') {
      // Three basic credit clicks cannot also pay for this layer.
      put(g, 'corroder')
      rez(g, 'ice_wall', prize.server!)
    }
    g.runner.extraPoints = g.goal - 2
    g.runner.credits = bank
    g.runner.clicks = clicks
    g.check()
    add(g, event)
    assert.equal(turn(g, list).pick.action.id, event)
    assert.throws(() => {
      for (let i = 0; i < clicks; i++) turn(g, list).play()
    }, () => g.winner === 'runner', event)
  }
  const g = fixture()
  add(g, 'reboot_blue_monday')
  assert.notEqual(turn(g, list).pick.action.id, 'reboot_blue_monday')
})

test('Sell duplicate programs, stopping before the last answer to visible ice', () => {
  const g = fixture()
  rez(g, 'ice_wall', 'rd')
  for (let i = 0; i < 3; i++) add(g, 'corroder')
  g.runner.credits = 0
  play(g.play(add(g, 'reboot_freelance_coding_contract')), hardPilot(g, 'runner'))
  assert.equal(g.runner.credits, 6)
  assert.deepEqual(g.runner.hand.map(t => t.id), ['corroder'])
})

test('Stakeout takes the free run and buys the missing breaker, saving credits on spare copies', () => {
  const g = fixture()
  rez(g, 'ice_wall', 'rd')
  put(g, 'gordian_blade')
  g.runner.deck = []
  for (const id of ['gordian_blade', 'gordian_blade', 'inside_job', 'corroder', 'corroder']) add(g, id, 'deck')
  g.runner.credits = 3
  play(g.play(add(g, 'reboot_stakeout')), hardPilot(g, 'runner'))
  assert.deepEqual(g.runner.hand.map(t => t.id).sort(), ['corroder', 'inside_job'])
  assert.equal(g.runner.credits, 2)
})

test('Tinkering targets the ice blocking a winning steal even with other exposed servers', () => {
  const g = fixture(), prize = put(g, 'priority_requisition', 'new')
  prize.faceup = true
  put(g, 'corroder')
  rez(g, 'enigma', 'rd')
  rez(g, 'enigma', prize.server!)
  add(g, 'tinkering')
  g.runner.extraPoints = g.goal - 3
  g.runner.clicks = 2
  g.check()
  const list = { priority_requisition: 3, enigma: 3 }
  assert.equal(turn(g, list).pick.action.id, 'tinkering')
  turn(g, list).play()
  assert.throws(() => turn(g, list).play(), () => g.winner === 'runner')
})

test('Known top-card points cannot be stolen from the bottom or paid for with post-run income', () => {
  const g = fixture()
  const bottom = add(g, 'reboot_showing_off')
  add(g, 'reboot_connect_the_dots')
  g.runner.credits = 4
  g.runner.extraPoints = g.goal - 2
  g.check()
  const { x } = turn(g, { napd_contract: 3 })
  x.rd = ['napd_contract']
  const rd = x.server('rd')!
  assert.equal(run(x, rd).prize, 2)
  assert.equal(run(x, rd, 'reboot_showing_off').prize, undefined)
  assert.equal(run(x, rd, 'reboot_connect_the_dots').prize, undefined)
  play(g.play(bottom), hardPilot(g, 'runner'))
  observeCards(g.project('runner'), x.m)
  assert.deepEqual(x.m.revealed?.top, [])
})

test('Replace a breach only when the exact print funds the missing program and tag removal', () => {
  const g = fixture()
  rez(g, 'ice_wall', 'rd')
  rez(g, 'enigma', 'hq')
  g.runner.credits = 2
  const { x } = turn(g, { ice_wall: 3, enigma: 3 })
  x.v.decklist = { gordian_blade: 1, sure_gamble: 7 }
  x.v.phase = 'choice'
  x.v.runner.clicks = 1
  const use = (id: string) => eventChoice(x, { kind: 'choice', key: 'accept', label: '', answer: true }, id, '')!.score
  assert.ok(use('reboot_code_siphon') > use('code_siphon'))
  x.rd = ['priority_requisition']
  assert.equal(use('reboot_code_siphon'), 0)
})

test('Replay Networking only while another tag needs clearing', () => {
  const g = fixture(), card = add(g, 'networking')
  g.runner.tags = 2
  g.runner.credits = 1
  const pilot = hardPilot(g, 'runner')
  play(g.play(card), pilot)
  assert.equal(card.zone, 'hand')
  g.runner.credits++
  play(g.play(card), pilot)
  assert.equal(card.zone, 'discard')
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.credits, 1)
})

test('A protest current needs bad publicity and a repeat-scoring tax needs unscored copies', () => {
  const { x } = turn(fixture(), { napd_contract: 2 })
  const value = (id: string) => eventValue(x, id)!.score
  assert.ok(value('reboot_itinerant_protesters') < 1)
  x.v.corp.badPub = 2
  assert.ok(value('reboot_itinerant_protesters') > 5)
  x.v.corp.scored.push({ uid: 'one', id: 'napd_contract' })
  assert.ok(value('reboot_traffic_jam') > 5)
  x.v.corp.scored.push({ uid: 'two', id: 'napd_contract' })
  assert.ok(value('reboot_traffic_jam') < 1)
})

test('After an Argus steal avoid lethal damage, but do not float a tag into Scorched Earth with a full grip', () => {
  for (const size of [1, 5]) {
    const g = fixture('reboot_argus_security_protection_guaranteed')
    g.runner.clicks = 0
    for (let i = 0; i < size; i++) add(g, 'sure_gamble')
    play(g.access(add(g, 'priority_requisition')), hardPilot(g, 'runner', { scorched_earth: 3 }))
    assert.equal(g.runner.tags, size === 1 ? 1 : 0)
    assert.equal(g.runner.hand.length, size === 1 ? 1 : 3)
  }
})

test('Order R&D through a paid defense only when another paid attack remains', () => {
  for (const bank of [1, 2]) {
    const g = fixture()
    put(g, 'corroder')
    rez(g, 'ice_wall', 'rd')
    g.corp.deck = []
    for (const id of ['hedge_fund', 'priority_requisition', 'hedge_fund']) add(g, id, 'deck')
    g.runner.credits = bank
    g.runner.clicks = 1
    const list = { priority_requisition: 1, hedge_fund: 2, ice_wall: 1 }
    const pilot = hardPilot(g, 'runner', list)
    play(g.play(add(g, 'indexing')), pilot)
    assert.equal(g.corp.deck[0].id, bank === 2 ? 'priority_requisition' : 'hedge_fund')
    if (bank === 2) {
      const options = g['clickActions']('runner')
      const index = pilot({ side: 'runner', phase: 'action', options })
      play(options[index].exec!(), pilot)
      assert.equal(g.runner.scored[0]?.id, 'priority_requisition')
    }
  }
})

test('The ordering event cannot reuse a breaker counter on its projected return trip', () => {
  const g = fixture(), list = { priority_requisition: 2, ice_wall: 1 }
  rez(g, 'ice_wall', 'rd')
  const lady = put(g, 'cerberus_lady_h1')
  add(g, 'indexing')
  g.runner.clicks = 2
  const premium = (power: number) => {
    lady.counters.power = power
    const { x } = turn(g, list), rd = x.server('rd')!
    return run(x, rd, 'indexing').score - run(x, rd).score
  }
  assert.ok(premium(1) < 0)
  assert.ok(premium(2) > 0)
})
