import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { serverChoiceCost } from '../../ai/choiceCosts.ts'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { add, agenda, exercise, fixture, install, live, pass, run, start } from '../rulings/corpRulingsHelpers.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('The Corp removes the maximum free bad publicity offered by each print', () => {
  for (const [id, limit] of Object.entries({
    clone_retirement: 1, veterans_program: 2, reboot_veterans_program: 3, witness_tampering: 2, restoring_face: 2,
  })) {
    for (const total of [1, 4]) {
      const g = fixture()
      start(g)
      g.corp.badPub = total
      if (id === 'restoring_face') install(g, 'akitaro_watanabe', 'hq')
      const effect = id === 'witness_tampering' || id === 'restoring_face'
        ? g.play(add(g, id)) : g.score(agenda(g, id))
      exercise(effect, hardPilot(g, 'corp'))
      assert.equal(g.corp.badPub, Math.max(0, total - limit), id)
    }
  }
})

test('opening declarations favor unavoidable server damage and playable hosted income', () => {
  const corp = decks['starter-corp']
  const g = new Match('secret', { ...corp, cards: { ...corp.cards, reboot_project_genesis: 2 } }, decks['starter-runner'])
  const selected = decide(g.project('corp'), 'hard', {}).action
  assert.equal(selected.id, 'reboot_phlegethon')
  const m = new Match('mako', corp, {
    ...decks['starter-runner'], format: 'history:reboot-new_normal:', identity: 'reboot_mako_shuusei_black_sheep',
  })
  for (let i = 0; i < 5; i++) m.apply('runner', decide(m.project('runner'), 'hard', {}).action.key)
  const hosted = m.hosted(m.runner.identity)
  assert.ok(hosted.some(f => f.id === 'reboot_market_disruption'))
  assert.ok(hosted.some(f => f.id === 'reboot_bad_seed'))
  assert.ok(hosted.some(f => f.card.subtypes.includes('run')))
})

test('an empty grip and rig change both the safe group and the winning partition', () => {
  const g = fixture()
  start(g)
  g.runner.hand.length = 0
  const pulse = agenda(g, 'reboot_psychomagnetic_pulse')
  exercise(g.score(pulse), d => {
    const v = decisionView(g, d)
    if (!v.splitEffects) return pass(d)
    const best = decide(v, 'hard', {}).action.splitMask!
    if (v.side === 'corp') {
      // Separate net and core damage, so neither answer escapes them.
      assert.ok((best & 6) === 2 || (best & 6) === 4)
      // Give the Runner a way out to test their independent choice.
      return v.actions.findIndex(a => a.splitMask === 7)
    }
    assert.equal(best, 8)
    return v.actions.findIndex(a => a.splitMask === best)
  })
  assert.equal(g.winner, undefined)
})

test('the marked server forecast and the actual toll agree when losing credits is free', () => {
  const g = fixture()
  start(g)
  const p = agenda(g, 'reboot_project_oskoreia')
  exercise(g.score(p), d => d.options.findIndex(a => a.mode === 'rd'))
  run(g)
  for (const credits of [0, 5]) {
    g.runner.credits = credits
    g.runner.clicks = 2
    const x = context(g.project('runner'), 'hard', {})
    const tax = serverChoiceCost(x, x.server('rd')!, credits, 2)
    exercise(g.emit('runStart'), hardPilot(g, 'runner'))
    assert.deepEqual([2 - g.runner.clicks, credits - g.runner.credits], [tax.clicks, tax.credits])
    assert.equal(tax.clicks, Number(credits > 0))
  }
})

test('an empty pool denies a priced search, while the Corp declines a costly tutor for a drain', () => {
  const g = fixture()
  start(g)
  g.runner.credits = 0
  const size = g.corp.deck.length
  exercise(g.play(add(g, 'reboot_rate_hike')), hardPilot(g, 'runner'))
  assert.equal(g.corp.deck.length, size)
  g.runner.credits = 8
  g.corp.credits = 8
  exercise(g.play(add(g, 'reboot_rate_hike')), d =>
    d.side === 'runner' ? d.options.findIndex(t => t.mode === 6) : hardPilot(g, 'corp')(d))
  assert.equal(g.runner.credits, 2)
})

test('Furnace preserves a sole breaker but trades a duplicate for another access', () => {
  const g = fixture()
  start(g)
  const furnace = install(g, 'reboot_furnace')
  const first = install(g, 'corroder')
  const runner = hardPilot(g, 'runner', {})
  const breach = () => exercise(g.makeRun('rd'), d => d.focus === furnace ? runner(d) : pass(d))
  breach()
  assert.equal(first.zone, 'installed')
  const second = install(g, 'corroder')
  breach()
  assert.equal([first, second].filter(t => t.zone === 'installed').length, 1)
})

test('a free virus counter goes to ice that would otherwise charge the breaker a marking fee', () => {
  const g = fixture()
  start(g)
  live(g, 'ice_wall', 'hq')
  const gate = live(g, 'enigma', 'rd')
  install(g, 'reboot_moha')
  exercise(g.play(add(g, 'reboot_bad_seed')), hardPilot(g, 'runner', {}))
  assert.equal(gate.counters.virus, 1)
})

test('a trash declaration chooses a live opposing print over a spent card or a stealable agenda', () => {
  const g = fixture()
  start(g)
  add(g, 'scorched_earth', 'discard')
  const p = add(g, 'reboot_neutralizing_agent')
  exercise(g.install(p, undefined, Infinity), hardPilot(g, 'runner', {
    scorched_earth: 1, hedge_fund: 2, project_atlas: 3,
  }))
  assert.equal(p.marks['name:hedge_fund'], 1)
})

test('take tags instead of lethal score damage, but stop before a tag and the loss of the last clearing click', () => {
  const g = fixture()
  start(g)
  const runner = hardPilot(g, 'runner', { scorched_earth: 2 })
  g.runner.hand.length = 2
  const scout = live(g, 'reboot_talent_scout', 'rd')
  g.runner.clicks = 1
  exercise(g.makeRun('rd'), d => d.focus === scout ? runner(d) : pass(d))
  assert.equal(g.runner.tags, 0)
  exercise(g.score(agenda(g, 'reboot_armed_intimidation')), runner)
  assert.equal(g.runner.tags, 3)
})

test('a free power grant stays with the Corp and uses the full printed allowance', () => {
  const g = fixture()
  start(g)
  const shield = install(g, 'plascrete_carapace')
  const ice = live(g, 'reboot_almenara', 'rd')
  ice.counters.power = 1
  exercise(g.score(agenda(g, 'reboot_helium_3_deposit')), hardPilot(g, 'corp'))
  assert.equal(ice.counters.power, 5)
  assert.equal(shield.counters.power, 4)
})

test('a grouped search takes a way to score its first pick before either card reaches HQ', () => {
  const g = fixture()
  start(g)
  g.corp.hand.length = 0
  g.corp.credits = 13
  add(g, 'project_vitruvius', 'deck')
  add(g, 'biotic_labor', 'deck')
  const memory: Memory = {}
  exercise(g.score(agenda(g, 'reboot_the_future_is_now')), hardPilot(g, 'corp', {}, memory))
  assert.deepEqual(g.corp.hand.map(f => f.id).sort(), ['biotic_labor', 'project_vitruvius'])
  assert.equal(memory.searched, undefined)
})
