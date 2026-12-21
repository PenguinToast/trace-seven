import test from 'node:test'
import assert from 'node:assert/strict'
import { playbackBoard } from '../../engine/playbackBoard.ts'
import {
  add, agenda, exercise, fixture, install, live, pick, run, start, step, use,
} from '../rulings/corpRulingsHelpers.ts'

test('only the Corp gets an installed agenda’s overadvancement hint, including rewards several advances away', () => {
  for (const id of ['hostile_takeover', 'remastered_edition', 'embedded_reporting', 'project_yagi_uda',
    'project_beale', 'reboot_braintrust', 'oaktown_renovation', 'city_works_project']) {
    const g = fixture(true), p = agenda(g, id)
    const benefits = id !== 'hostile_takeover' && id !== 'remastered_edition'
    for (const viewer of ['corp', 'runner', 'spectator'] as const) {
      const card = g.project(viewer).servers.flatMap(s => s.root).find(f => f.uid === p.uid)!
      assert.equal(card.overadvanceBenefit, viewer === 'corp' && benefits ? true : undefined, id)
    }
    const recorded = playbackBoard(g.project('corp')).servers.flatMap(s => s.root).find(f => f.uid === p.uid)!
    assert.equal(recorded.overadvanceBenefit, undefined)
  }
})

test('the overadvancement hint on both printings of Ares is independent of available targets', () => {
  for (const id of ['project_ares', 'reboot_project_ares']) {
    const g = fixture(), p = agenda(g, id)
    const benefit = () => g.project('corp').servers.flatMap(s => s.root).find(f => f.uid === p.uid)!.overadvanceBenefit
    assert.equal(benefit(), true)
    for (const card of ['corroder', 'clone_chip', 'daily_casts']) install(g, card)
    assert.equal(benefit(), true)
    p.counters.advancement += 3
    assert.equal(benefit(), true)
  }
})

test('agendas with fixed charges enter the score area with their printed supply even when overadvanced', () => {
  for (const [id, counters] of Object.entries({
    flower_sermon: 5, lotus_haze: 3, proprionegation: 1, transport_monopoly: 2, the_basalt_spire: 2,
  })) {
    const g = fixture(), p = agenda(g, id)
    p.counters.advancement += 2
    exercise(g.score(p))
    assert.ok(g.corp.scored.includes(p))
    assert.equal(p.counters.agenda, counters, id)
    assert.ok(!p.counters.advancement)
  }
})

test('Remastered Edition supplies a fourth advancement to Yagi', () => {
  const g = fixture(), remaster = agenda(g, 'remastered_edition')
  exercise(g.score(remaster))
  assert.equal(remaster.counters.agenda, 1)
  assert.ok(g.project('runner').corp.scored[0].scoreEffect)
  const yagi = agenda(g, 'project_yagi_uda')
  use(g, remaster, (d) => pick(d, yagi))
  assert.equal(remaster.counters.agenda, 0)
  assert.ok(!g.project('runner').corp.scored[0].scoreEffect)
  assert.equal(yagi.counters.advancement, 4)
  exercise(g.score(yagi))
  assert.equal(yagi.counters.agenda, 1)
})

test('Both seats see ongoing effects in the correct score area between decisions', () => {
  const g = fixture()
  for (const side of ['corp', 'runner'] as const)
    for (const id of ['superconducting_hub', 'salvo_testing', 'offworld_office', 'oracle_thinktank', 'let_them_dream']) {
      const p = add(g, id)
      g.move(p, 'scored', side)
    }
  for (const side of ['corp', 'runner'] as const) {
    const v = g.project(side)
    assert.deepEqual(v.corp.scored.filter(p => p.scoreEffect).map(p => p.id), ['superconducting_hub', 'salvo_testing'])
    assert.deepEqual(v.runner.scored.filter(p => p.scoreEffect).map(p => p.id), ['oracle_thinktank', 'let_them_dream'])
  }
})

test('Transferred counters persist even when their score-area effect becomes inactive', () => {
  const g = fixture(), vacheron = add(g, 'project_vacheron')
  g.move(vacheron, 'scored', 'runner')
  assert.ok(g.project('corp').runner.scored[0].scoreEffect)
  g.move(vacheron, 'scored', 'corp')
  const transferred = g.project('runner').corp.scored[0]
  assert.equal(transferred.counters?.agenda, 4)
  assert.equal(transferred.scoreEffect, false)
})

test('Stegodon derezzes only off-server ice and penalizes breakers for that run alone', () => {
  const g = fixture()
  exercise(g.score(agenda(g, 'stegodon_mk_iv')))
  const attacked = live(g, 'palisade', 'rd'), other = live(g, 'tithe', 'hq')
  const breaker = install(g, 'cleaver')
  const before = g.strength(breaker), credits = g.corp.credits
  g.active = 'runner'
  run(g)
  exercise(g.emit('runStart'), (d) => {
    assert.ok(!d.options.some((o) => o.card === attacked.uid))
    return pick(d, other)
  })
  assert.ok(!other.rezzed && attacked.rezzed)
  assert.equal(g.strength(breaker), before - 2)
  assert.equal(g.corp.credits, credits + 1)
  run(g)
  assert.equal(g.strength(breaker), before)
})

test('Élivágar can derez an asset to disable its hand-size penalty', () => {
  const g = fixture(true), keeling = live(g, 'dr_vientiane_keeling')
  exercise(g.emit('turnStart'))
  assert.equal(g.handSize('runner'), 3)
  exercise(g.score(agenda(g, 'elivagar_bifurcation')), (d) => pick(d, keeling))
  assert.equal(keeling.rezzed, false)
  assert.equal(g.handSize('runner'), 5)
  exercise(g.emit('turnStart'))
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const counters = g.project(seat).log.filter(line => line.includes(keeling.card.title) && line.includes('power counter'))
    assert.deepEqual(counters, [1, 2].map(n => `${keeling.card.title} · +1 power counter (${n} total)`))
  }
})

test('Above the Law and SDS trash different installed card types without requiring tags', () => {
  for (const id of ['above_the_law', 'sds_drone_deployment']) {
    const g = fixture()
    const program = install(g, 'cleaver'), resource = install(g, 'paules_cafe')
    const [target, safe] = id === 'above_the_law' ? [resource, program] : [program, resource]
    exercise(g.score(agenda(g, id)), (d) => {
      assert.ok(!d.options.some((o) => o.card === safe.uid))
      return pick(d, target)
    })
    assert.equal(target.zone, 'discard')
    assert.equal(safe.zone, 'installed')
  }
})

test('Kimberlite uses printed costs even when Palisade was rezzed free', () => {
  const g = fixture(), ice = live(g, 'palisade', 'hq')
  const breaker = install(g, 'cleaver'), console = install(g, 'carnivore')
  const hidden = install(g, 'leech')
  hidden.faceup = false
  exercise(g.score(agenda(g, 'kimberlite_field')), (d) => {
    assert.ok(!d.options.some((o) => o.card === console.uid || o.card === hidden.uid))
    return pick(d, ice, breaker)
  })
  assert.equal(ice.zone, 'discard')
  assert.equal(breaker.zone, 'discard')
  assert.equal(console.zone, 'installed')
  assert.equal(hidden.zone, 'installed')
})

test('Let Them Dream reveals an agenda from Archives and can bury it under R&D', () => {
  const g = fixture(), target = add(g, 'greenmail', 'discard')
  exercise(g.score(agenda(g, 'let_them_dream')), (d) => pick(d, 'Archives', target, 'Bottom of R&D'))
  assert.equal(g.corp.deck.at(-1), target)
  assert.ok(g.project('runner').log.includes('corp reveals Greenmail · Let Them Dream'))
})

test('Embedded Reporting stacks a revealed operation for Post-Truth Dividend to draw', () => {
  const g = fixture(), reporting = agenda(g, 'embedded_reporting')
  reporting.counters.advancement++
  exercise(g.score(reporting))
  const target = g.corp.deck.find((p) => p.card.type === 'operation')!
  exercise(g.emit('turnEnd'), (d) => pick(d, 'Yes', target))
  assert.equal(reporting.counters.agenda, 1)
  assert.ok(g.project('runner').log.includes('corp reveals ' + target.card.title + ' · Embedded Reporting'))
  assert.equal(g.corp.deck[0], target)
  g.serial += 2
  exercise(g.score(agenda(g, 'post_truth_dividend')))
  assert.equal(target.zone, 'hand')
})

test('Corp spends Next Big Thing from either score area and can return just one of the four drawn cards', () => {
  for (const side of ['corp', 'runner'] as const) {
    const g = fixture(), p = agenda(g, 'next_big_thing')
    exercise(side === 'corp' ? g.score(p) : g.access(p))
    assert.ok(g[side].scored.includes(p))
    assert.ok(g.activeCards('corp').includes(p))
    assert.equal(p.counters.agenda, 1)
    const [returned, ...kept] = g.corp.deck.slice(0, 4)
    g.corp.clicks = 1
    use(g, p, (d) => pick(d, returned, 'Decline'))
    assert.equal(g.corp.clicks, 0)
    assert.equal(p.counters.agenda, 0)
    assert.equal(returned.zone, 'deck')
    assert.ok(kept.every((q) => g.corp.hand.includes(q)))
  }
})

test('Bellona pays 5 and Revontulet drains 3 when it scores', () => {
  const g = fixture()
  live(g, 'magistrate_revontulet')
  const credits = g.corp.credits
  exercise(g.score(agenda(g, 'bellona')))
  assert.equal(g.corp.credits, credits + 5)
  assert.equal(g.runner.credits, 2)
})

test('Salvo can damage on its own score and again when Méliès grants a click', () => {
  const g = fixture()
  g.goal = 7
  exercise(g.score(agenda(g, 'salvo_testing')))
  assert.equal(g.runner.core, 1)
  const clicks = g.corp.clicks
  exercise(g.score(agenda(g, 'melies_city_luxury_line')))
  assert.equal(g.runner.core, 2)
  assert.equal(g.runner.hand.length, 3)
  assert.equal(g.corp.clicks, clicks + 1)
})

test('See How They Run gives a tag before the psi game and changes damage type on a mismatch', () => {
  for (const bid of [1, 2]) {
    const g = fixture()
    exercise(g.score(agenda(g, 'see_how_they_run')), (d) => {
      assert.equal(g.runner.tags, 1)
      return d.side === 'corp' ? 1 : bid
    })
    assert.equal(g.corp.credits, 4)
    assert.equal(g.runner.credits, 5 - bid)
    assert.equal(g.runner.hand.length, 4)
    assert.equal(g.runner.core, bid === 1 ? 0 : 1)
  }
})

test('stealing Fujii does 2 net damage and stealing the Basalt Spire can recover a card', () => {
  const g = fixture(), recovery = add(g, 'hedge_fund', 'discard')
  g.active = 'runner'
  g.goal = 7
  exercise(g.access(add(g, 'fujii_asset_retrieval')))
  assert.equal(g.runner.hand.length, 3)
  assert.equal(g.runner.core, 0)
  exercise(g.access(add(g, 'the_basalt_spire')), (d) => pick(d, 'Yes', recovery))
  assert.ok(g.corp.hand.includes(recovery))
})

test('Tomorrow’s Headline tags either way, but only a scored Witch Hunt resets tags at action phase end', () => {
  for (const side of ['corp', 'runner'] as const) {
    const g = fixture()
    g.active = side
    g.runner.tags = 4
    for (const id of ['tomorrows_headline', 'witch_hunt']) {
      const p = agenda(g, id)
      exercise(side === 'corp' ? g.score(p) : g.access(p))
    }
    assert.equal(g.corp.badPub, 1)
    assert.equal(g.runner.tags, 5)
    assert.equal(!!g.project(side)[side].scored[1].scoreEffect, side === 'corp')
    exercise(g.emit('actionEnd'))
    assert.equal(g.runner.tags, side === 'corp' ? 3 : 5)
    assert.ok(!g.project(side)[side].scored[1].scoreEffect)
  }
})

test('Sacrifice Zone pays only for the first advance action, then damages once for a success elsewhere', () => {
  const g = fixture()
  const zone = install(g, 'sacrifice_zone_expansion', 'new')
  start(g)
  const credits = g.corp.credits
  exercise(g.score(agenda(g, 'stoke_the_embers')), (d) => pick(d, zone))
  assert.equal(g.corp.credits, credits + 3)
  step(g, 'advance', zone)
  step(g, 'advance', zone)
  assert.equal(g.corp.credits, credits + 4)
  assert.equal(zone.counters.advancement, 3)
  g.active = 'runner'
  g.serial++
  const r = run(g)
  r.server = zone.server!
  exercise(g.emit('success'))
  assert.equal(g.runner.hand.length, 5)
  r.server = 'rd'
  exercise(g.emit('success'))
  exercise(g.emit('success'))
  assert.equal(g.runner.hand.length, 4)
  assert.equal(zone.counters.advancement, 2)
})
