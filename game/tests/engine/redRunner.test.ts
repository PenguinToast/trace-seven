import test from 'node:test'
import assert from 'node:assert/strict'
import type { Decision } from '../../engine/api.ts'
import {
  add,
  activate,
  exercise,
  fixture,
  identity,
  install,
  pass,
  pick,
  run,
  start,
  step,
  use,
} from '../rulings/corpRulingsHelpers.ts'
import { cardAbilities } from '../../engine/actions.ts'
import { installFee } from '../../engine/installPlan.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { reopen } from './restore.ts'

function runner() {
  const g = fixture()
  g.serial = 7
  g.active = 'runner'
  g.runner.credits = 30
  g.runner.clicks = 4
  g.runner.hand = []
  g.corp.hand = []
  g.corp.deck = []
  for (let i = 0; i < 10; i++) add(g, 'hedge_fund', 'deck')
  identity(g, 'iain_stirling_retired_spook')
  return g
}
const yes = (d: Decision) => (d.options.some(o => o.answer) ? d.options.findIndex(o => o.answer) : pass(d))
test('Los and Keros gain only once while rezzing and derezzing newly rezzed ice', () => {
  const g = runner(),
    r = install(g, 'rubicon_switch')
  identity(g, 'los_data_hijacker')
  install(g, 'keros_mcintyre')
  install(g, 'network_exchange')
  const t = install(g, 'ice_wall', 'rd'),
    q = add(g, 'ice_wall')
  assert.equal(installFee(g, q, 0, 'rd'), 2)
  exercise(g.install(q, 'hq', Infinity))
  activate(g, t)
  activate(g, q)
  assert.equal(g.runner.credits, 32)
  use(g, r, d => pick(d, t))
  assert.equal(g.runner.credits, 33)
  assert.equal(t.rezzed, false)
  activate(g, t)
  for (const k of ['rd', 'hq', 'archives']) g.flags['success:' + k] = 1
  exercise(g.play(add(g, 'exploit')), d => pick(d, t, q))
  assert.ok(!q.rezzed && !t.rezzed)
  exercise(g.play(add(g, 'reshape')), d => pick(d, t, q))
  assert.equal(t.server, 'hq')
})
test('Spot reveals a root card and Mad Dash scores after stealing', () => {
  const g = runner(),
    pad = install(g, 'pad_campaign', 'new')
  add(g, 'hedge_fund')
  exercise(g.play(add(g, 'spot_the_prey')), d => (d.phase === 'choice' ? pick(d, pad, 'HQ') : pass(d)))
  assert.ok(g.project('runner').log.some(t => t.includes('reveals PAD Campaign')))
  add(g, 'project_atlas', 'deck')
  const dash = add(g, 'mad_dash')
  exercise(g.play(dash), d => (d.phase === 'choice' ? pick(d, 'R&D') : pass(d)))
  assert.equal(dash.zone, 'scored')
  assert.equal(g.runner.points, 3)
})
test('Surveillance buys distinct hidden accesses only after its source has gone', () => {
  const g = runner(),
    p = install(g, 'counter_surveillance')
  add(g, 'project_atlas', 'deck')
  add(g, 'project_atlas', 'deck')
  g.runner.tags = 2
  use(g, p, d => (d.phase === 'choice' ? pick(d, 'R&D', '2') : pass(d)))
  assert.equal(g.runner.credits, 28)
  assert.equal(g.runner.points, 4)
})
test('Möbius grants credits on the second success and both accesses can inform', () => {
  const g = runner()
  install(g, 'maw')
  install(g, 'aeneas_informant')
  add(g, 'hedge_fund')
  add(g, 'hedge_fund')
  add(g, 'pad_campaign', 'deck')
  const p = add(g, 'mobius')
  exercise(g.play(p), yes)
  assert.equal(g.runner.credits, 36 - p.card.cost!)
  assert.equal(g.corp.hand.length, 1)
})
test('NRDB 47 · Secretary hosts a revealed program for later installation and Rosetta swaps it for a non-virus', () => {
  const g = runner(),
    secretary = add(g, 'customized_secretary'),
    b = add(g, 'corroder', 'deck')
  exercise(g.install(secretary, undefined, Infinity), d =>
    d.options.some(o => o.card === b.uid) ? pick(d, b) : pass(d),
  )
  assert.equal(b.host, secretary)
  use(g, secretary, d => pick(d, b))
  assert.ok(!b.host && g.rig.includes(b))
  const q = install(g, 'rosetta_2_0'),
    t = add(g, 'yog_0', 'deck')
  use(g, q, d => pick(d, b, t))
  assert.equal(t.zone, 'installed')
  assert.equal(g.runner.credits, 25)
})
test('Icebreakers gain printed interfaces and the first boost lasts for the run', () => {
  const g = runner(),
    b = install(g, 'corroder'),
    t = install(g, 'ice_wall', 'rd')
  activate(g, t)
  install(g, 'dedicated_processor')
  install(g, 'adjusted_matrix')
  exercise(g.play(add(g, 'system_seizure')))
  assert.ok(g.subtype(b, 'ai'))
  const r = run(g)
  r.ice = t
  r.subs = g.subs(t).map(s => new EncounterRow(s))
  const offers = cardAbilities(g, 'runner', { phase: 'encounter-ice' }).filter(o => o.card === b.uid)
  exercise(offers.find(o => o.label.includes('+4'))!.exec!())
  exercise(offers.find(o => o.breakCount === 1)!.exec!())
  assert.ok(r.subs[0].broken)
  r.boosts = {}
  assert.equal(g.strength(b), 6)
})
test('Archives forces a discard, the mining accident costs credits, and Bloo Moose removes a spent event', () => {
  const g = runner()
  identity(g, 'alice_merchant_clan_agitator')
  const q = add(g, 'hedge_fund')
  add(g, 'hedge_fund')
  exercise(g.makeRun('archives'), d => (d.options.some(o => o.card === q.uid) ? pick(d, q) : pass(d)))
  assert.equal(q.zone, 'discard')
  g.corp.credits = 6
  exercise(g.play(add(g, 'mining_accident')), yes)
  assert.equal(g.corp.credits, 1)
  install(g, 'bloo_moose')
  const t = add(g, 'sure_gamble', 'discard'),
    cr = g.runner.credits
  exercise(g.emit('turnStart'), d => pick(d, t))
  assert.equal(g.runner.credits, cr + 2)
})
test('NRDB 43 · Stim trades grip cards for extra central accesses and Rip Deal recovers cards without stealing', () => {
  const g = runner(),
    stim = install(g, 'severnius_stim_implant')
  add(g, 'project_atlas', 'deck')
  add(g, 'project_atlas', 'deck')
  const first = add(g, 'sure_gamble'),
    last = add(g, 'sure_gamble')
  use(g, stim, d => (d.phase === 'choice' ? pick(d, '2', first, last, 'R&D') : pass(d)))
  assert.equal(g.runner.points, 4)
  assert.equal(first.zone, 'discard')
  const hidden = add(g, 'hostile_takeover', 'deck')
  add(g, 'hedge_fund', 'deck')
  exercise(g.makeRun('rd'), pass)
  assert.equal(hidden.zone, 'deck')
  add(g, 'project_atlas')
  exercise(g.play(add(g, 'rip_deal')), d => (d.options.some(o => o.card === first.uid) ? pick(d, first) : yes(d)))
  assert.equal(first.zone, 'hand')
  assert.equal(g.runner.points, 4)
})
test('Dummy Box pays a matching grip card only against Corp trash attempts', () => {
  const g = runner(),
    box = install(g, 'dummy_box'),
    p = install(g, 'corroder'),
    q = add(g, 'corroder')
  exercise(g.trashMany([p, box], 'corp'), d => pick(d, p, q))
  assert.equal(box.zone, 'discard')
  assert.equal(q.zone, 'discard')
  assert.equal(p.zone, 'installed')
})
test('Clan Vengeance counts damage instances but the Armory counts cards', () => {
  const g = runner(),
    arm = install(g, 'salvaged_vanadis_armory'),
    clan = install(g, 'clan_vengeance')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  add(g, 'hedge_fund')
  add(g, 'hedge_fund')
  exercise(g.damage(2, 'net'))
  assert.equal(clan.counters.power, 1)
  use(g, clan)
  use(g, arm)
  assert.equal(g.corp.deck.length, 8)
  assert.equal(g.corp.hand.length, 1)
})
test('Bag refills an empty grip, Respirocytes draws after damage and Dadiana punishes an empty pool', () => {
  const g = runner()
  const bag = add(g, 'bug_out_bag')
  exercise(g.install(bag), d => pick(d, '4', /4₡/))
  exercise(g.emit('turnEnd'), pass)
  assert.equal(g.runner.hand.length, 4)
  const cell = install(g, 'respirocytes'),
    d = install(g, 'dadiana_chacon')
  g.gain('runner', -g.runner.credits)
  exercise(g.payments.settle(g), pass)
  assert.equal(d.zone, 'discard')
  assert.equal(g.runner.hand.length, 1)
  assert.equal(cell.counters.power, 1)
})
test("Diana's Hunt grants a temporary free installation and Leave No Trace derezzes fresh ice", () => {
  const g = runner(),
    t = install(g, 'ice_wall', 'rd')
  activate(g, t)
  const b = add(g, 'corroder')
  exercise(g.play(add(g, 'dianas_hunt')), d => (d.phase === 'choice' ? pick(d, b, 'R&D') : pass(d)))
  assert.equal(b.zone, 'discard')
  t.rezzed = false
  exercise(g.play(add(g, 'leave_no_trace')), d =>
    d.phase === 'choice' ? pick(d, 'R&D') : d.options.some(o => o.kind === 'rez') ? pick(d, t) : pass(d),
  )
  assert.ok(!t.rezzed)
})
test('Both run boosts and Mars count installed programs, grip, clans and tags', () => {
  const g = runner(),
    b = install(g, 'corroder')
  install(g, 'clan_vengeance')
  g.runner.tags = 2
  exercise(g.play(add(g, 'mars_for_martians')))
  for (const id of ['lean_and_mean', 'pushing_the_envelope']) {
    let boosted = false
    exercise(g.play(add(g, id)), d => {
      if (g.run && g.strength(b) === 4) boosted = true
      return pass(d)
    })
    assert.ok(boosted)
  }
})

test('Surveillance resumes a hidden access before choosing the next card', () => {
  const g = fixture(true)
  g.active = 'runner'
  const p = install(g, 'counter_surveillance')
  g.runner.tags = 2
  add(g, 'project_atlas', 'deck')
  add(g, 'pad_campaign', 'deck')
  start(g)
  step(g, 'ability', p)
  for (let i = 0; i < 30; i++) {
    const v = g.project(g.project('runner').decision)
    if (v.phase === 'access') break
    const next = v.actions.find(a => /^(R&D|2|Pass priority|Continue|Approach)/.test(a.label)) ?? v.actions[0]
    g.apply(v.side, next.key)
  }
  const restored = reopen(g)
  assert.deepEqual(restored.project('runner').actions, g.project('runner').actions)
  assert.ok(g.run)
  for (const h of [g, restored]) {
    for (let i = 0; i < 3; i++) h.apply('runner', h.project('runner').actions[0].key)
    assert.equal(h.runner.points, 2)
  }
})
test('Paying for Prey with a gang member pauses for the Corp before the ice is trashed', () => {
  for (const prey of [true, false]) {
    const g = fixture(true)
    g.active = 'runner'
    const p = install(g, 'muertos_gang_member'),
      q = install(g, 'pad_campaign', 'new')
    const wall = install(g, 'ice_wall', 'hq')
    activate(g, wall)
    install(g, 'corroder')
    const event = add(g, 'prey')
    start(g)
    step(g, prey ? 'play' : 'ability', prey ? event : p)
    for (let i = 0; i < 30; i++) {
      const v = g.project(g.project('runner').decision)
      const next = v.side === 'corp' && p.zone === 'discard' ? v.actions.find(a => a.card === q.uid) : undefined
      if (next) {
        assert.deepEqual(reopen(g).project('corp'), v)
        g.apply(v.side, next.key)
        break
      }
      const t =
        (v.phase === 'choice'
          ? v.actions.find(a => a.card === p.uid || a.label === 'HQ' || a.answer)
          : v.actions.find(a => a.label.includes('Fully break'))) ??
        v.actions.find(a => /^(Pass|Continue|Approach)/.test(a.label)) ??
        v.actions[0]
      g.apply(v.side, t.key)
    }
    assert.ok(q.rezzed)
    if (prey) assert.equal(wall.zone, 'discard')
  }
})

test('Māui loads for HQ ice immediately and restricts its recurring credits to that server', () => {
  const g = runner()
  install(g, 'ice_wall', 'hq')
  install(g, 'ice_wall', 'hq')
  const m = install(g, 'maui')
  assert.equal(m.counters.credit, 2)
  const r = run(g)
  assert.equal(g.money('runner'), 30)
  r.server = 'hq'
  assert.equal(g.money('runner'), 32)
})

test('Daredevil draws only for the first heavily defended route, independently of Build Script', () => {
  const g = runner()
  install(g, 'ice_wall', 'hq')
  install(g, 'ice_wall', 'hq')
  install(g, 'daredevil')
  exercise(g.play(add(g, 'build_script')))
  assert.equal(g.runner.hand.length, 2)
  exercise(g.makeRun('rd'), pass)
  exercise(g.makeRun('hq'), pass)
  exercise(g.makeRun('hq'), pass)
  assert.equal(g.runner.hand.length, 4)
})

test('The Archivist imposes a trace on a security agenda and grants enough link to defeat it', () => {
  const g = runner()
  install(g, 'the_archivist')
  exercise(g.emit('score', add(g, 'azef_protocol')), pass)
  assert.equal(g.corp.badPub, 1)
})

test('Corporate Defector reveals the basic draw but keeps the mandatory draw private', () => {
  const g = fixture()
  install(g, 'corporate_defector')
  add(g, 'project_atlas', 'deck')
  start(g)
  add(g, 'hedge_fund', 'deck')
  step(g, 'draw')
  const log = g.project('runner').log
  assert.ok(log.some(t => t.includes('Corporate Defector reveals Hedge Fund')))
  assert.ok(!log.some(t => t.includes('Project Atlas')))
})
