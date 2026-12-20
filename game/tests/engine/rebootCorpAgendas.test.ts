import assert from 'node:assert/strict'
import test from 'node:test'
import { advanceReason } from '../../engine/actions.ts'
import { installFee, waiveInstallCost } from '../../engine/installPlan.ts'
import { add, agenda, exercise, fixture, install, live, pick, run, scored, start, step, use } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

test('Gish Gallop can score from a hidden root at turn start without advancements', () => {
  const g = fixture()
  start(g)
  const p = install(g, 'reboot_gish_gallop', 'new')
  assert.ok(!p.faceup && !g.canScore(p))
  exercise(g.emit('turnStart'), d => pick(d, 'No'))
  assert.equal(p.zone, 'installed')
  exercise(g.emit('turnStart'), d => pick(d, 'Yes'))
  assert.ok(g.corp.scored.includes(p))
})

test('Plausible Deniability protects repeated central accesses for just one turn, once per game', () => {
  const g = fixture()
  start(g)
  const p = add(g, 'reboot_plausible_deniability', 'deck')
  run(g)
  const credits = g.corp.credits
  exercise(g.access(p), d => pick(d, 'Yes', /Pay 2/))
  exercise(g.access(p))
  assert.equal(g.corp.credits, credits - 2)
  assert.equal(p.zone, 'deck')
  delete g.flags['lockSteal:' + p.id]
  exercise(g.access(p))
  assert.ok(g.runner.scored.includes(p))
})

test('Mindmap needs an actual grip card to pay its steal cost', () => {
  const g = fixture()
  start(g)
  const p = install(g, 'reboot_mindmap_optimization', 'new')
  for (const t of [...g.runner.hand]) g.move(t, 'discard')
  g.runner.core = 1
  assert.equal(g.advancement(p), p.card.advancement! - 1)
  run(g)
  exercise(g.access(p))
  assert.equal(p.zone, 'installed')
  const card = add(g, 'sure_gamble')
  const muscle = live(g, 'ben_musashi', p.server)
  add(g, 'cleaver')
  exercise(g.access(p))
  assert.equal(p.zone, 'installed')
  g.move(muscle, 'discard')
  exercise(g.access(p), d => pick(d, /Steal/i, card))
  assert.ok(g.runner.scored.includes(p))
  assert.equal(card.zone, 'discard')
})

test('CAMB advances itself despite the basic advance restriction, then Netbranes can move one counter', () => {
  const g = fixture()
  start(g)
  const p = install(g, 'reboot_project_camb', 'new')
  const t = install(g, 'reboot_adaptive_netbranes', 'new')
  assert.ok(p.faceup && advanceReason(g, p))
  g.corp.badPub = 2
  for (let i = 0; i < 4; i++) exercise(g.emit('turnEnd'))
  assert.equal(p.counters.advancement, 4)
  assert.equal(g.corp.badPub, 0)
  assert.equal(g.advancement(t), t.card.advancement! - 1)
  t.counters.advancement = g.advancement(t)
  exercise(g.score(t))
  const ice = install(g, 'ice_wall', 'rd')
  run(g)
  exercise(g.emit('runStart'), d => pick(d, p, ice))
  assert.equal(p.counters.advancement, 3)
  assert.equal(ice.counters.advancement, 1)
})

test('Oskoreia retargets after a score and its toll counts as spending during a run', () => {
  const g = fixture()
  start(g)
  const p = agenda(g, 'reboot_project_oskoreia')
  exercise(g.score(p), d => d.options.findIndex(o => o.pickPurpose === 'targetServer' && o.mode === 'hq'))
  assert.equal(p.marks['server:hq'], 1)
  exercise(g.score(agenda(g, 'reboot_smear_campaign')), d =>
    d.options[0].pickPurpose === 'order' ? 0 :
      d.options.findIndex(o => o.pickPurpose === 'targetServer' && o.mode === 'rd'))
  assert.equal(g.corp.badPub, 1)
  assert.equal(p.marks['server:hq'], undefined)
  assert.equal(p.marks['server:rd'], 1)
  run(g)
  g.runner.clicks = 2
  exercise(g.emit('runStart'), d => pick(d, /click/i))
  assert.equal(g.runner.clicks, 1)
  assert.equal(g.flags.firstRunClickLost, 1)
})

test('Horoscope names a design, opens the grip and adds an unavoidable cost to basic or discounted installs', () => {
  const g = fixture()
  start(g)
  const p = agenda(g, 'reboot_oddly_specific_horoscope')
  const target = add(g, 'cleaver')
  exercise(g.score(p), d => Math.max(0, d.options.findIndex(o => o.id === target.id)))
  assert.equal(g.mod('openGrip'), 1)
  assert.equal(installFee(g, target), target.card.cost! + 3)
  assert.equal(installFee(g, target, waiveInstallCost(g)), 3)
  assert.equal(installFee(g, target, Infinity), 0)
})

test('Uncanny Compulsion fixes the two outer cards after shuffling the others', () => {
  const g = fixture()
  start(g)
  const cards = ['hedge_fund', 'ice_wall', 'enigma', 'rototurret'].map(id => add(g, id, 'discard'))
  exercise(g.score(agenda(g, 'reboot_uncanny_compulsion')), d => pick(d, ...cards))
  assert.ok(cards.every(t => g.corp.deck.includes(t)))
  assert.equal(g.corp.deck[0], cards[2])
  assert.equal(g.corp.deck.at(-1), cards[3])
})

test('The Runner chooses one Pulse partition after restoring and takes only those effects', () => {
  let g = fixture()
  start(g)
  const p = agenda(g, 'reboot_psychomagnetic_pulse')
  step(g, 'credit')
  step(g, 'score', p)
  const choose = (seat: 'corp' | 'runner', index: number) => {
    const v = g.project(seat)
    g.apply(seat, v.actions[index].key)
  }
  choose('corp', 1)
  g = reopen(g)
  const grip = g.runner.hand.length
  choose('runner', 1)
  assert.equal(g.flags.nextClicks, -2)
  assert.equal(g.runner.hand.length, grip - 2)
  assert.equal(g.runner.core, 0)
})

test('A Pulse group with only program trash remains legal if the rig has no eligible program', () => {
  const g = fixture()
  start(g)
  const hidden = install(g, 'cleaver')
  hidden.faceup = false
  const p = agenda(g, 'reboot_psychomagnetic_pulse')
  step(g, 'credit')
  step(g, 'score', p)
  const choices = g.project('corp').actions
  assert.equal(choices.length, 7)
  g.apply('corp', choices[0].key)
  const grip = g.runner.hand.length
  g.apply('runner', g.project('runner').actions[0].key)
  assert.equal(hidden.zone, 'installed')
  assert.equal(g.runner.hand.length, grip)
  assert.equal(g.runner.core, 0)
  assert.equal(g.flags.nextClicks ?? 0, 0)
  assert.equal(g.actingSeat, 'corp')
})

test('Reboot score-area income, retrieval, hand-size and trash effects share the ordinary card zones', () => {
  const g = fixture()
  start(g)
  const a = scored(g, 'reboot_nostalgiologists', 2)
  const hedge = add(g, 'hedge_fund', 'discard')
  use(g, a)
  assert.equal(a.counters.agenda, 1)
  assert.equal(hedge.zone, 'hand')
  live(g, 'viktor_1_0', 'rd')
  let credits = g.corp.credits
  exercise(g.score(agenda(g, 'reboot_chronal_retrofitting')))
  assert.equal(g.corp.credits, credits + 1)
  g.move(a, 'discard')
  const hardware = install(g, 'dorm_computer')
  exercise(g.score(agenda(g, 'reboot_power_grid_reroute')), d => pick(d, 'Hardware'))
  assert.equal(hardware.zone, 'discard')
  for (const t of [...g.corp.scored]) g.move(t, 'discard')
  scored(g, 'reboot_communalink_rollout')
  assert.equal(g.handSize('runner'), 6)
  g.runner.tags = 1
  assert.equal(g.handSize('corp'), 8)
  scored(g, 'reboot_zero_waste_agrefineries')
  credits = g.corp.credits
  exercise(g.emit('turnStart'), d => pick(d, 'Yes'))
  exercise(g.draw('runner', 2))
  assert.equal(g.corp.credits, credits + 1)
})
