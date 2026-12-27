import test from 'node:test'
import { eventByNumber } from '../../engine/eventWindow.ts'
import * as L from '../../engine/logMessages.ts'
import assert from 'node:assert/strict'
import { add, fixture, label, next, options, play, put, rez, run, use } from '../rulings/rigCases.ts'

test('Hackerspace funds both unique installs at zero credits and loses the hand-size bonus when one leaves', () => {
  const g = fixture()
  const host = put(g, 'hackerspace')
  const companion = add(g, 'mystic_maemi')
  const connection = add(g, 'avgustina_ivanovskaya')
  g.runner.credits = 0
  for (const p of [companion, connection]) {
    assert.ok(g.canInstall(p))
    play(g.install(p))
    assert.equal(p.host, host)
  }
  assert.equal(g.handSize('runner'), 7)
  assert.equal(g.handSize('corp'), 5)
  play(g.uninstall(connection, 'hand'))
  assert.equal(g.handSize('runner'), 5)
  play(g.trash(host))
  assert.equal(companion.zone, 'discard')
  assert.equal(connection.zone, 'hand')
})

test('K2CP Turbine applies to conventional icebreakers and never to Mayfly', () => {
  const g = fixture()
  const a = put(g, 'cleaver'), b = put(g, 'mayfly')
  const before = [g.strength(a), g.strength(b)]
  const turbine = put(g, 'k2cp_turbine')
  assert.deepEqual([g.strength(a), g.strength(b)], [before[0] + 2, before[1]])
  play(g.trash(turbine))
  assert.deepEqual([g.strength(a), g.strength(b)], before)
})

test('score eligibility tracks core damage, capped bad publicity and the installation turn', () => {
  const g = fixture()
  g.active = 'corp'
  const dependence = put(g, 'ontological_dependence', 'new')
  dependence.counters.advancement = 3
  assert.equal(g.canScore(dependence), false)
  add(g, 'sure_gamble')
  play(g.damage(1, 'core'))
  assert.equal(g.canScore(dependence), true)
  const capture = put(g, 'regulatory_capture', 'new')
  play(g.badPublicity(5))
  capture.counters.advancement = 1
  assert.equal(g.canScore(capture), false)
  capture.counters.advancement++
  assert.equal(g.canScore(capture), true)
  const audit = put(g, 'vulnerability_audit', 'new')
  audit.counters.advancement = 4
  assert.equal(g.canScore(audit), false)
  g.serial += 2
  assert.equal(g.canScore(audit), true)
})

test('Charm Offensive cannot trash Kessleroid and the Corp can still replace it at zero credits', () => {
  // Reduced from random-deck seed 555531.
  const g = fixture()
  const ice = rez(g, 'kessleroid')
  add(g, 'kessleroid', 'discard')
  play(g.play(add(g, 'charm_offensive')), d => {
    assert.ok(!d.options.some(o => o.card === ice.uid))
    return next(d)
  })
  assert.equal(ice.zone, 'installed')
  g.corp.credits = 0
  g.active = 'corp'
  const nextIce = add(g, 'ballista')
  play(g.install(nextIce, 'hq'))
  assert.equal(ice.zone, 'discard')
  assert.equal(ice.marks.byCorp, 1)
  assert.equal(nextIce.zone, 'installed')
  assert.equal(g.corp.credits, 0)
})

test('Running Hot pays a hosted credit and core damage together before the event becomes active', () => {
  const g = fixture()
  const maemi = put(g, 'mystic_maemi')
  const twinning = put(g, 'the_twinning')
  const damage = add(g, 'steelskin_scarring')
  const event = add(g, 'running_hot')
  maemi.counters.credit = 1
  let ordered = false
  play(g.play(event), d => {
    if (d.prompt === 'Resolve which ability first?') {
      assert.equal(g.runner.core, 1)
      assert.equal(damage.zone, 'discard')
      assert.equal(event.zone, 'other')
      assert.ok(!g.activeCards('runner').includes(event))
      assert.deepEqual(new Set(d.options.map(o => o.card)), new Set([damage.uid, twinning.uid]))
      ordered = true
      return d.options.findIndex(o => o.card === damage.uid)
    }
    return next(d)
  })
  assert.ok(ordered)
  assert.equal(twinning.counters.power, 1)
  assert.equal(g.runner.hand.length, 2)
  assert.equal(event.zone, 'discard')
})

test('Nuvem finishes an operation after it goes to Archives', () => {
  const g = fixture('nuvem_sa_law_of_the_land')
  g.active = 'corp'
  const op = add(g, 'hedge_fund')
  const top = g.corp.deck[0]
  play(g.play(op), d => {
    assert.ok(g.corp.discard.includes(op))
    return next(d)
  })
  assert.equal(top.zone, 'discard')
  assert.equal(g.corp.credits, 36)
})

test('Arissana cannot act outside a run and only trashes the original installation', () => {
  for (const reinstalled of [true, false]) {
    const g = fixture(undefined, 'arissana_rocha_nahu_street_artist')
    const q = add(g, 'cleaver')
    const r = run(g)
    r.flags.offRun = 1
    assert.equal(options(g, g.runner.identity).length, 0)
    r.flags.offRun = 0
    use(g, g.runner.identity)
    if (reinstalled) {
      play(g.trash(q))
      play(g.install(q))
    }
    g.flags.blank = 1
    play(g.emit('runEnd'))
    assert.equal(q.zone, reinstalled ? 'installed' : 'discard')
  }
})

test('Hush allows payment on Attini at threat 3 until it leaves the host', () => {
  const g = fixture()
  const ice = rez(g, 'attini')
  const hush = put(g, 'hush')
  g.corp.points = 3
  add(g, 'sure_gamble')
  const r = run(g, ice)
  play(g.fireSub(ice, r.subs[0]))
  assert.equal(g.runner.credits, 28)
  assert.equal(g.runner.hand.length, 1)
  play(g.trash(hush))
  g.corp.points = 3
  play(g.fireSub(ice, r.subs[1]))
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.money('runner'), 28)
})

test('Afterimage owns the bypass payment across The Twinning’s intervening gain', () => {
  const g = fixture()
  const ice = rez(g, 'lethe')
  put(g, 'afterimage')
  put(g, 'penumbral_toolkit')
  put(g, 'the_twinning')
  run(g, ice)
  play(g.encounterIce(ice))
  for (const side of ['corp', 'runner'] as const) {
    const view = g.project(side)
    const payment = view.resources!.find(d => d.reason === 'paid')!
    const at = (n: number) => view.log[view.log.length + n - view.logCount! - 1]
    assert.equal(payment.amount, -2)
    assert.equal(typeof payment.owner, 'number')
    assert.equal(at(payment.fundingAt!), 'Spent 2 credits from Penumbral Toolkit')
    assert.match(at(payment.fundingAt! + 1), /^The Twinning/)
    assert.equal(at(Number(payment.owner)), 'Bypassed Lethe · Afterimage · 2 stealth credits')
    assert.ok(payment.cause?.kind === 'event')
    const bypass = eventByNumber(view, payment.cause.event)
    const funding = eventByNumber(view, payment.fundingEvent)
    assert.ok(bypass?.kind === 'run' && bypass.bypass)
    assert.ok(funding?.kind === 'effect' && funding.type === 'funding')
    assert.equal(payment.action?.id, 'afterimage')
    assert.deepEqual(bypass.action, payment.action)
    assert.deepEqual(funding.action, payment.action)
  }
})

test('An included cost follows its declared result across earlier and later announcements', () => {
  const g = fixture()
  const ice = rez(g, 'lethe')
  put(g, 'afterimage')
  put(g, 'penumbral_toolkit')
  run(g, ice)
  // Insert lines inside the settling rule itself, where both a first-result
  // policy and a lookup of the latest line would pick the wrong entry.
  const report = g.report.bind(g)
  g.report = ((event, text, audience, detail) => {
    if (event.kind !== 'run' || !event.bypass) return report(event, text, audience, detail)
    g.log(L.run(L.msg('Encounter ice')))
    g.log(L.runner(L.msg('Pass priority')), 'runner')
    const entry = report(event, text, audience, detail)
    g.log(L.run(L.msg('Pass priority')))
    return entry
  }) as typeof g.report
  play(g.encounterIce(ice))
  const owners = new Set<number>()
  for (const viewer of ['corp', 'runner', 'omni'] as const) {
    const v = g.project(viewer)
    const debit = v.resources!.find(d => d.reason === 'paid')!
    const bypass = v.events!.find(e => e.kind === 'run' && e.bypass)!
    assert.equal(debit.owner, bypass.at)
    owners.add(bypass.at)
  }
  assert.equal(owners.size, 2, 'the private line advances only the Runner and omniscient transcripts')
})

test('Afterimage bypasses Lethe with stealth credits but does not avoid its tag', () => {
  const g = fixture()
  const ice = rez(g, 'lethe')
  const image = put(g, 'afterimage')
  const kit = put(g, 'penumbral_toolkit')
  run(g, ice)
  play(g.encounterIce(ice))
  assert.equal(g.runner.tags, 1)
  assert.equal(kit.counters.credit, 2)
  assert.equal(g.runner.credits, 30)
  run(g, ice)
  play(g.encounterIce(ice), d => {
    assert.doesNotMatch(d.prompt ?? '', /stealth credits to bypass/)
    return next(d)
  })
  assert.equal(g.runner.tags, 1)
  assert.ok(image.zone === 'hand' || kit.zone === 'hand')
})

test('Corsair lowers barrier strength for another fracter using a stealth credit', () => {
  const g = fixture()
  const ice = rez(g, 'palisade')
  const corsair = put(g, 'corsair')
  const cleaver = put(g, 'cleaver')
  const mantle = put(g, 'mantle')
  run(g, ice)
  play(g.encounterIce(ice), d => {
    if (d.phase === 'encounter-ice' && mantle.counters.credit)
      return d.options.findIndex(o => o.card === corsair.uid && o.dynamic === 'pump')
    if (d.phase === 'encounter-ice' && !g.run!.subs[0].broken) {
      assert.equal(g.strength(ice), -1)
      return d.options.findIndex(o => o.card === cleaver.uid && o.kind === 'dynamic-ability')
    }
    return next(d)
  })
  assert.equal(g.strength(ice), 2)
  assert.equal(g.run!.subs[0].by, cleaver)
  assert.equal(mantle.counters.credit, 0)
})

test('Odore can break for free with three virtual resources, even on an empty credit pool', () => {
  const g = fixture()
  const ice = rez(g, 'tithe')
  const odore = put(g, 'odore')
  const r = run(g, ice)
  r.phase = 'encounter-ice'
  g.boost(odore, 3)
  put(g, 'amelia_earhart')
  put(g, 'trickster_taka')
  assert.equal(options(g, odore, r.phase).length, 0)
  put(g, 'fencer_fueno')
  g.runner.credits = 0
  use(g, odore, r.phase)
  assert.equal(r.subs.filter(s => s.broken).length, 1)
  assert.equal(g.runner.credits, 0)
})

test('Amelia counts multiaccess on HQ and R&D, then drains the Corp at turn start', () => {
  const g = fixture()
  const amelia = put(g, 'amelia_earhart')
  for (const server of ['rd', 'archives', 'hq', 'rd']) {
    run(g, undefined, server).accessed = 3
    play(g.emit('runEnd'))
  }
  assert.equal(amelia.counters.power, 3)
  g.run = undefined
  play(g.emit('turnStart'), d => label(d, /^Yes/))
  assert.equal(amelia.zone, 'discard')
  assert.equal(g.corp.credits, 20)
})

test('Jeitinho adds a zero-point assassination each qualifying turn and wins on the third', () => {
  const g = fixture()
  for (let n = 1; n <= 3; n++) {
    const p = put(g, 'jeitinho')
    g.flags['success:rd'] = g.flags['success:hq'] = 1
    g.flags['success:archives'] = 0
    play(g.emit('turnEnd'))
    assert.ok(g.rig.includes(p))
    g.flags['success:archives'] = 1
    const score = () => play(g.emit('turnEnd'))
    if (n === 3) assert.throws(score, () => g.winner === 'runner' && g.reason === 'Three assassination agendas')
    else score()
    assert.equal(g.runner.scored.length, n)
    assert.equal(g.runner.points, 0)
    g.serial += 2
  }
})

test('Zwicky distinguishes a nested Tranquility credit gain from the next agenda gain', () => {
  const g = fixture('the_zwicky_group_invisible_hands')
  g.active = 'corp'
  const office = put(g, 'offworld_office', 'new')
  const award = put(g, 'architect_deployment_test', 'new')
  const grid = rez(g, 'tranquility_home_grid', 'new')
  const asset = add(g, 'nico_campaign', 'deck')
  award.counters.advancement = 5
  office.counters.advancement = 4
  g.flags['rootInstall:' + grid.server] = 0
  play(g.score(award), d => {
    const i = d.options.findIndex(o => o.card === asset.uid || o.server === grid.server)
    return i < 0 ? next(d) : i
  })
  assert.ok(asset.rezzed)
  assert.equal(g.corp.credits, 32)
  assert.equal(g.corp.hand.length, 0)
  play(g.score(office))
  assert.equal(g.corp.hand.length, 1)
})
