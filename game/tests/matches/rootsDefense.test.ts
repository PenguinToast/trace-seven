import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import { actions } from './driver.ts'
import { target, label, choose, proceed, attack, finish, during, start } from './roots.ts'

for (const id of ['b_1001', 'bio_vault', 'embolus', 'the_red_room']) test(id + ' can spend its counter to deny the breach', () => {
  const g = fixture(true), agenda = install(g, 'project_atlas', 'new')
  const root = live(g, id, id === 'b_1001' ? 'new' : id === 'the_red_room' ? 'hq' : agenda.server)
  if (id === 'b_1001') g.runner.tags = 1
  else if (id === 'bio_vault') root.counters.advancement = 2
  else root.counters.power = 1
  g.apply('corp', 'stop/approach-ice/always')
  attack(g, agenda)
  during(g, a => a.kind === 'ability' && a.card === root.uid)
  finish(g)
  assert.deepEqual([agenda.zone, g.runner.tags, root.counters.power || 0], ['installed', 0, 0])
  if (id === 'bio_vault') assert.equal(root.zone, 'discard')
})

for (const id of ['panic_button', 'signal_jamming', 'ryon_knight', 'self_destruct', 'georgia_emelyov'])
  test(id + ' can fire from the approach window of a run', () => {
    const g = fixture(true), root = live(g, id, id === 'panic_button' ? 'hq' : 'new')
    const ice = live(g, 'ice_wall', id === 'georgia_emelyov' ? 'hq' : root.server)
    g.apply('corp', 'stop/approach-ice/always')
    g.active = 'runner'
    start(g)
    if (id === 'ryon_knight') for (let i = 0; i < 3; i++) choose(g, label(/^Gain 1 credit$/))
    choose(g, a => a.kind === 'run' && a.server === ice.server)
    during(g, a => a.kind === 'ability' && a.card === root.uid)
    if (id === 'georgia_emelyov') choose(g, label(/HQ/))
    if (id === 'panic_button') assert.deepEqual([g.corp.hand.length, g.corp.credits], [6, 4])
    if (id === 'signal_jamming') assert.equal(g.run?.flags.noInstall, 1)
    if (id === 'ryon_knight') assert.equal(g.runner.core, 1)
    if (id === 'self_destruct') assert.equal(ice.zone, 'discard')
    proceed(g)
    assert.equal(g.run, undefined)
    if (id === 'self_destruct') assert.equal(g.runner.hand.length, 2)
    if (id === 'georgia_emelyov') assert.deepEqual([g.runner.hand.length, g.corp.credits, root.server], [4, 3, 'hq'])
  })

for (const id of ['fractal_threat_matrix', 'mason_bellamy', 'henry_phillips', 'valley_grid', 'synth_dna_modification', 'chief_slee'])
  test(id + ' responds to the subroutines actually broken during the encounter', () => {
    const g = fixture(true), root = live(g, id)
    const ap = id === 'synth_dna_modification'
    live(g, ap ? 'neural_katana' : 'ice_wall', root.server)
    const breaker = install(g, ap ? 'mimic' : 'cleaver')
    const cards = g.runner.deck.slice(0, 2)
    g.runner.tags = 1
    attack(g, root)
    if (id !== 'chief_slee') during(g, a => a.card === breaker.uid && !!a.breakQuote)
    finish(g)
    if (id === 'chief_slee') assert.equal(root.counters.power, 1)
    if (id === 'fractal_threat_matrix') assert.ok(cards.every(c => g.runner.discard.includes(c)))
    if (id === 'mason_bellamy') assert.equal(g.runner.clicks, 2)
    if (id === 'henry_phillips') assert.equal(g.corp.credits, 7)
    if (id === 'valley_grid') assert.equal(g.handSize('runner'), 4)
    if (ap) assert.equal(g.runner.hand.length, 4)
  })

test('Running HQ unlocks Off the Grid and lowers the Reduced Service tariff', () => {
  const g = fixture(true), block = live(g, 'off_the_grid')
  const root = live(g, 'reduced_service')
  root.counters.power = 2
  g.active = 'runner'
  start(g)
  assert.ok(!actions(g).some(a => a.kind === 'run' && a.server === block.server))
  choose(g, a => a.kind === 'run' && a.server === 'hq')
  proceed(g)
  if (g.decisionState().choice.choose === 'trigger-order') choose(g, target(block))
  proceed(g)
  assert.equal(block.zone, 'discard')
  assert.equal(root.counters.power, 1)
})

test('Mwanza counts four deck accesses plus itself when the breach ends', () => {
  const g = fixture(true), root = live(g, 'mwanza_city_grid', 'rd')
  for (let i = 0;i < 4; i++) add(g, 'ice_wall', 'deck')
  attack(g, root)
  during(g, target(root))
  finish(g)
  assert.equal(g.corp.credits, 15)
})

test('Front Company damages the first Archives run even though its own server is elsewhere', () => {
  const g = fixture(true), root = live(g, 'front_company')
  g.active = 'runner'
  start(g)
  assert.ok(!actions(g).some(a => a.kind === 'run' && a.server === root.server))
  for (let i = 0;i < 2; i++) {
    choose(g, a => a.kind === 'run' && a.server === 'archives')
    finish(g)
    assert.equal(g.runner.hand.length, 3)
  }
})
