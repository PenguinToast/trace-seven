import test from 'node:test'
import assert from 'node:assert/strict'
import type { Match } from '../../engine.ts'
import { add, fixture, identity, install, live } from '../rulings/corpRulingsHelpers.ts'
import { actions } from './driver.ts'
import { opt, target, label, decline, choose, proceed, answer, finish, begin, withCorpCard, rezRoot, use, start } from './roots.ts'

function end(g: Match) {
  const clicks = g[g.active].clicks
  for (let i = 0; i < clicks; i++) choose(g, a => a.kind === 'credit')
  choose(g, a => a.kind === 'end-turn')
}

test('Daily Quest pays the Runner on success and withholds the next Corp payout for that server', () => {
  for (const stealIncome of [true, false]) {
    const g = withCorpCard('daily_quest'), root = install(g, 'daily_quest', 'new')
    g.move(g.corp.hand[0], 'discard')
    start(g)
    rezRoot(g, root)
    finish(g)
    assert.ok(root.rezzed)
    const before = g.corp.credits
    end(g)
    finish(g)
    if (stealIncome) {
      choose(g, a => a.kind === 'run' && a.server === root.server)
      finish(g)
    }
    end(g)
    finish(g)
    assert.deepEqual([g.runner.credits, g.corp.credits], stealIncome ? [10, before + 3] : [9, before + 6])
  }
})

test('Nihilo adds a tag and bad publicity while Phat gains power in the same discard phase', () => {
  const g = fixture(true), n = live(g, 'nihilo_agent'), phat = live(g, 'phat_gioan_baotixita')
  g.move(g.corp.hand[0], 'discard')
  start(g)
  end(g)
  proceed(g)
  if (g.decisionState().choice.choose === 'trigger-order') choose(g, target(phat))
  finish(g)
  assert.deepEqual([g.runner.tags, g.corp.badPub, n.counters.power, phat.counters.power], [1, 1, 2, 1])
})

test('CPC pays for only the first basic credit action', () => {
  const g = withCorpCard('cpc_generator')
  live(g, 'cpc_generator')
  g.active = 'runner'
  start(g)
  for (let i = 0; i < 2; i++) choose(g, label(/^Gain 1 credit$/))
  assert.deepEqual([g.runner.credits, g.corp.credits], [7, 6])
})

test('A tied Kuwinda trace builds power and leaves the grip intact', () => {
  const g = fixture(true), root = live(g, 'kuwinda_k4h1u3')
  begin(g)
  answer(g, root, opt(true))
  finish(g)
  assert.deepEqual([root.zone, root.counters.power, g.runner.hand.length], ['installed', 1, 5])
})

test('Janaína collects the hosted payout and may install herself again', () => {
  const g = fixture(true), root = live(g, 'janaina_jk_dumont_kindelan')
  start(g)
  use(g, root)
  choose(g, target(root))
  if (actions(g).some(label(/^New remote/))) choose(g, label(/^New remote/))
  finish(g)
  assert.deepEqual([root.zone, !!root.rezzed, g.corp.credits, g.corp.clicks], ['installed', false, 8, 2])
})

test('Vaporframe installs a second ice for free on its own server', () => {
  const g = fixture(true), root = live(g, 'vaporframe_fabricator'), outer = add(g, 'ice_wall')
  install(g, 'palisade', root.server)
  start(g)
  use(g, root)
  choose(g, target(outer))
  choose(g, label(/Server 1/))
  choose(g, decline)
  finish(g)
  assert.equal(outer.server, root.server)
  assert.deepEqual([g.corp.credits, g.corp.clicks], [5, 2])
})

for (const id of ['ronin', 'expose', 'mavirus', 'cyberdex_virus_suite', 'kala_ghoda_real_tv'])
  test(id + ' spends itself for its printed effect from the main menu', () => {
    const g = fixture(true), root = live(g, id), virus = install(g, 'leech'), top = g.runner.deck[0]
    if (id === 'expose' || id === 'ronin') root.counters.advancement = 4
    g.corp.badPub = 5
    virus.counters.virus = 3
    begin(g)
    if (id === 'kala_ghoda_real_tv') answer(g, root, decline)
    finish(g)
    use(g, root)
    finish(g)
    assert.equal(root.zone, 'discard')
    if (id === 'ronin') assert.equal(g.runner.hand.length, 2)
    if (id === 'expose') assert.equal(g.corp.badPub, 1)
    if (id === 'cyberdex_virus_suite' || id === 'mavirus') assert.equal(virus.counters.virus || 0, 0)
    if (id === 'kala_ghoda_real_tv') assert.equal(top.zone, 'discard')
  })

test('A tag from Zealous Judge triggers Mr. Stone and costs a click plus a credit', () => {
  const g = fixture(true)
  g.runner.tags = 1
  const root = live(g, 'zealous_judge')
  live(g, 'mr_stone')
  start(g)
  use(g, root)
  finish(g)
  assert.deepEqual([g.runner.tags, g.runner.hand.length, g.corp.clicks, g.corp.credits], [2, 4, 2, 4])
})

test('Net Analytics can draw when a City Surveillance tag is avoided or later removed', () => {
  for (const avoid of [true, false]) {
    const g = fixture(true)
    live(g, 'net_analytics')
    live(g, 'city_surveillance')
    if (avoid) install(g, 'decoy')
    g.active = 'runner'
    begin(g)
    choose(g, label(/tag/i))
    if (avoid) {
      choose(g, opt(true))
      assert.equal(g.runner.tags, 0)
    } else {
      finish(g)
      assert.equal(g.runner.tags, 1)
      choose(g, label(/remove.*tag/i))
    }
    choose(g, opt(true))
    finish(g)
    assert.deepEqual([g.runner.tags, g.corp.hand.length], [0, 6])
  }
})

test('Storgotic converts a matching trash by Vera into net damage on the same turn', () => {
  const g = fixture(true), card = add(g, 'cleaver')
  identity(g, 'rene_loup_arcemont_party_animal')
  const vera = live(g, 'vera_ivanovna_shuyskaya'), root = live(g, 'storgotic_resonator')
  const agenda = install(g, 'project_atlas', 'new')
  agenda.counters.advancement = 3
  start(g)
  choose(g, a => a.kind === 'score' && a.card === agenda.uid)
  choose(g, target(agenda))
  answer(g, vera, opt(true))
  answer(g, vera, label(/^Cleaver$/))
  finish(g)
  assert.deepEqual([root.counters.power, card.zone], [1, 'discard'])
  use(g, root)
  finish(g)
  assert.deepEqual([root.counters.power, g.runner.hand.length], [0, 4])
})
