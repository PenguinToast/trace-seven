import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { run } from '../../ai/runner/runs.ts'
import { scoreDenial } from '../../ai/runner/denial.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

test('Use an installed payout to unlock an income event with the last two clicks', () => {
  for (const id of ['armitage_codebusting', 'reboot_armitage_codebusting', 'magnum_opus']) {
    const g = fixture()
    put(g, id)
    const payout = add(g, 'sure_gamble')
    for (let i = 0; i < 3; i++) add(g, 'mimic')
    g.runner.credits = 3
    g.runner.clicks = 2
    play(g['actionPhase']('runner', g.runner), hardPilot(g, 'runner', {}))
    assert.equal(g.runner.credits, 9)
    assert.equal(payout.zone, 'discard')
  }
})

test('A draw for protection can earn the credit from Professional Contacts', () => {
  const g = fixture()
  put(g, 'professional_contacts')
  g.runner.credits = 5
  g.runner.clicks = 1
  play(g['actionPhase']('runner', g.runner), hardPilot(g, 'runner', { blood_in_the_water: 3 }))
  assert.equal(g.runner.hand.length, 1)
  assert.equal(g.runner.credits, 6)
})

test('Bank with a draw at a full grip, reserving the last cards of a short stack', () => {
  for (const size of [8, 5]) {
    const g = fixture()
    put(g, 'professional_contacts')
    add(g, 'sure_gamble')
    for (let i = 0; i < 3; i++) add(g, 'femme_fatale')
    add(g, 'sure_gamble')
    g.runner.deck.length = size
    g.runner.credits = 4
    g.runner.clicks = 1
    play(g['actionPhase']('runner', g.runner), hardPilot(g, 'runner', {}))
    assert.equal(g.runner.credits, 5)
    assert.equal(g.runner.hand.length, size === 8 ? 6 : 5)
  }
})

test('Install draw with income before taking a basic draw', () => {
  const g = fixture()
  rez(g, 'ice_wall', 'rd')
  rez(g, 'ice_wall', 'hq')
  add(g, 'professional_contacts')
  add(g, 'femme_fatale')
  add(g, 'femme_fatale')
  g.runner.credits = 5
  g.runner.clicks = 2
  for (const kind of ['play', 'ability']) {
    const options = g['clickActions']('runner')
    g['current'] = { side: 'runner', phase: 'action', options }
    const x = context(g.project('runner'), 'hard', {}, { ice_wall: 3 })
    const { action } = rank(x)!
    assert.equal(action.kind, kind)
    play(options[x.v.actions.indexOf(action)].exec!())
  }
  assert.equal(g.runner.credits, 1)
  assert.equal(g.runner.hand.length, 3)
})

test('Keep the last credits for a priced steal and buy extra accesses with surplus cash', () => {
  const g = fixture()
  add(g, 'r_d_interface')
  for (let i = 0; i < 3; i++) add(g, 'femme_fatale')
  g.runner.clicks = 1
  const pick = (cash: number) => {
    g.runner.credits = cash
    const options = g['clickActions']('runner')
    return options[hardPilot(g, 'runner', { napd_contract: 3 })({ side: 'runner', phase: 'action', options })]
  }
  assert.equal(pick(4).server, 'rd')
  assert.equal(pick(14).id, 'r_d_interface')
  // A compulsory next run still needs cash for the steal.
  put(g, 'always_be_running')
  g.flags.acted = 1
  assert.notEqual(pick(7).id, 'r_d_interface')
  assert.equal(pick(14).id, 'r_d_interface')
})

test('Free memory for a breaker without selling the income program to buy it right back', () => {
  const g = fixture()
  const engine = put(g, 'magnum_opus')
  const search = put(g, 'self_modifying_code')
  const breaker = add(g, 'gordian_blade')
  g.runner.credits = 11
  const install = g['clickActions']('runner').find(a => a.kind === 'play' && a.card === breaker.uid)!
  play(install.exec!(), hardPilot(g, 'runner', { enigma: 3 }))
  assert.ok(g.rig.includes(engine))
  assert.ok(g.rig.includes(breaker))
  assert.equal(search.zone, 'discard')
})

test('Avoid repeated visits to a known campaign until the access is worth paying for', () => {
  const g = fixture()
  const campaign = rez(g, 'adonis_campaign', 'new')
  for (let i = 0; i < 3; i++) add(g, 'femme_fatale')
  const list = { adonis_campaign: 3 }
  for (const cash of [3, 14]) {
    g.runner.credits = cash
    g['current'] = { side: 'runner', phase: 'action', options: g['clickActions']('runner') }
    const x = context(g.project('runner'), 'hard', {}, list)
    assert.equal(run(x, x.server(campaign.server!)!).score > 0, cash === 14)
    play(g.makeRun(campaign.server!), hardPilot(g, 'runner', list))
    assert.equal(campaign.zone === 'discard', cash === 14)
  }
})

test('Checking for a scoring discount depends on the points it can score from hand', () => {
  const g = fixture()
  const card = put(g, 'reboot_sansan_city_grid', 'new')
  const check = (short: number) => {
    const x = context(g.project('runner'), 'hard', {}, {
      reboot_sansan_city_grid: 2, project_beale: short, reboot_napd_contract: 3 - short,
    })
    return scoreDenial(x, x.server(card.server!)!, 9)
  }
  assert.equal(check(0), 0)
  assert.ok(check(1) > 0)
  assert.ok(check(1) < check(3))
})
