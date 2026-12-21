import assert from 'node:assert/strict'
import test from 'node:test'
import {
  add,
  agenda,
  exercise,
  fixture,
  identity,
  install,
  live,
  pass,
  pick,
  run,
  scored,
  start,
  step,
  use,
} from '../rulings/corpRulingsHelpers.ts'
import { canRez } from '../../engine/rez.ts'
import { programLocked } from '../../engine/pieces.ts'

test('Heritage replaces the top card after drawing, and Kala Ghoda can look at and trash the stack top', () => {
  const g = fixture(),
    t = g.corp.hand[0]
  exercise(g.play(add(g, 'heritage_committee')), d => pick(d, t))
  assert.equal(g.corp.deck[0], t)
  const tv = live(g, 'kala_ghoda_real_tv')
  exercise(g.emit('turnStart'), d => pick(d, 'Yes'))
  const top = g.runner.deck[0]
  use(g, tv)
  assert.equal(top.zone, 'discard')
})

test('Mumbad swaps protecting ice; Navi Mumbai stops non-breaker paid abilities but preserves access abilities', () => {
  const g = fixture(),
    a = live(g, 'ice_wall', 'rd'),
    b = live(g, 'ice_wall', 'rd')
  live(g, 'mumbad_city_grid', 'rd')
  run(g)
  exercise(g.emit('passIce', b), d => pick(d, a))
  assert.equal(g.servers.find(s => s.id === 'rd')!.ice[0], b)
  live(g, 'navi_mumbai_city_grid', 'rd')
  const ds = install(g, 'datasucker')
  assert.ok(programLocked(g, ds))
  assert.ok(!programLocked(g, ds, true))
  assert.ok(!programLocked(g, install(g, 'mimic')))
})

test('Faceup advancement, transfer, and PAD Factory’s score lock', () => {
  const g = fixture(),
    co = live(g, 'mumbad_construction_co'),
    pad = live(g, 'pad_factory')
  const hidden = agenda(g, 'hostile_takeover'),
    wall = live(g, 'ice_wall', 'hq')
  exercise(g.emit('turnStart'))
  exercise(g.play(add(g, 'dedication_ceremony')), d => {
    assert.ok(!d.options.some(q => q.card === hidden.uid))
    return pick(d, co)
  })
  assert.equal(co.counters.advancement, 4)
  use(g, co, d => pick(d, wall))
  assert.equal(wall.counters.advancement, 1)
  g.corp.clicks = 2
  use(g, pad, d => pick(d, hidden))
  assert.ok(!g.canScore(hidden))
  g.serial++
  assert.ok(g.canScore(hidden))
})

test('Assembly Lines installs from HQ, the Temple funds a rez and the Museum shuffles an archived card', () => {
  const g = fixture()
  const line = live(g, 'advanced_assembly_lines'),
    temple = add(g, 'mumba_temple')
  use(g, line, d => pick(d, temple, /New/))
  exercise(g.rez(temple, Infinity))
  g.corp.credits = 0
  const wall = install(g, 'ice_wall', 'rd')
  exercise(g.rez(wall))
  assert.ok(wall.rezzed)
  live(g, 'museum_of_history')
  exercise(g.emit('turnStart'), d => pick(d, line))
  assert.equal(line.zone, 'deck')
})

test('NRDB 153 · Lakshmi protects all copies even after Product Recall removes it', () => {
  const g = fixture(),
    lak = live(g, 'lakshmi_smartfabrics')
  assert.equal(lak.counters.power, 1)
  live(g, 'ice_wall', 'rd')
  live(g, 'mumba_temple')
  const a = add(g, 'hostile_takeover'),
    b = add(g, 'hostile_takeover')
  use(g, lak, d => pick(d, a))
  const before = g.corp.credits
  exercise(g.play(add(g, 'product_recall')), d => pick(d, lak))
  assert.equal(g.corp.credits, before + lak.card.trash!)
  exercise(g.access(b))
  assert.equal(b.zone, 'hand')
})

test('Agroplex triggers Palana only once and Disposable HQ bottoms any subset', () => {
  const g = fixture()
  identity(g, 'palana_foods_sustainable_growth')
  start(g)
  live(g, 'palana_agroplex')
  const before = g.corp.credits
  exercise(g.emit('turnStart'))
  exercise(g.draw('runner', 1))
  assert.equal(g.corp.credits, before + 1)
  const t = g.corp.hand[0]
  exercise(g.access(add(g, 'disposable_hq', 'deck')), d =>
    d.options.some(o => o.card === t.uid) ? pick(d, t) : pass(d),
  )
  assert.equal(g.corp.deck.at(-1), t)
})

test('Unprotected assets draw, pay, damage and recover an operation only without ice', () => {
  const g = fixture(),
    bank = live(g, 'commercial_bankers_group')
  install(g, 'ice_wall', bank.server!)
  live(g, 'bio_ethics_association')
  live(g, 'clone_suffrage_movement')
  live(g, 'sensie_actors_union')
  const op = add(g, 'hedge_fund', 'discard'),
    other = g.corp.hand[0]
  const grip = g.runner.hand.length,
    before = g.corp.credits
  exercise(g.emit('turnStart'), d => pick(d, 'Yes', other, op))
  assert.equal(g.corp.credits, before)
  assert.equal(g.runner.hand.length, grip - 1)
  assert.equal(op.zone, 'hand')
  assert.equal(other.zone, 'deck')
})

test('Political Dealings installs the second card of a draw; Clones gives another point on score', () => {
  const g = fixture()
  start(g)
  exercise(g.play(add(g, 'clones_are_not_people')))
  live(g, 'political_dealings')
  const a = add(g, 'hostile_takeover', 'deck')
  add(g, 'hedge_fund', 'deck')
  exercise(g.draw('corp', 2), d => pick(d, 'Yes', /New/))
  assert.equal(a.zone, 'installed')
  a.counters.advancement = 2
  exercise(g.score(a))
  assert.equal(g.corp.scored.length, 2)
})

test('City Hall searches for an Alliance operation. Consulting Visit can play Lateral Growth, which then installs', () => {
  const g = fixture(),
    hall = live(g, 'mumbad_city_hall')
  g.corp.clicks = 4
  g.corp.credits = 10
  const visit = add(g, 'consulting_visit', 'deck'),
    lat = add(g, 'lateral_growth', 'deck'),
    wall = add(g, 'ice_wall')
  use(g, hall, d => pick(d, visit, lat, wall, /New/))
  assert.equal(lat.zone, 'discard')
  assert.equal(wall.zone, 'installed')
  assert.equal(g.corp.clicks, 2)
})

test('Surat discounts a rez anywhere and an out-of-faction stock exchange pays on itself', () => {
  const g = fixture()
  identity(g, 'palana_foods_sustainable_growth')
  live(g, 'surat_city_grid', 'rd')
  const target = install(g, 'ice_wall', 'hq')
  const t = install(g, 'ice_wall', 'rd')
  const before = g.corp.credits
  exercise(g.rez(t, Infinity), d => pick(d, target))
  assert.ok(target.rezzed)
  assert.equal(g.corp.credits, before)
  live(g, 'indian_union_stock_exchange')
  assert.equal(g.corp.credits, before + 1)
})

test('Jeeves refunds a click exactly once after three basic credit actions', () => {
  const g = fixture()
  start(g)
  live(g, 'jeeves_model_bioroids')
  for (let i = 0; i < 3; i++) step(g, 'credit')
  assert.equal(g.corp.clicks, 1)
  step(g, 'credit')
  assert.equal(g.corp.clicks, 0)
})

test('NRDB 139 · Raman swaps the newly drawn operation, and a successful trace transfers a credit', () => {
  const g = fixture()
  start(g)
  live(g, 'raman_rai')
  const h = add(g, 'hedge_fund', 'deck'),
    ice = add(g, 'ice_wall', 'discard'),
    op = add(g, 'product_recall', 'discard')
  exercise(g.draw('corp', 1), d => pick(d, ice, op))
  assert.equal(op.zone, 'hand')
  assert.equal(h.zone, 'discard')
  assert.equal(h.faceup, false)
  assert.equal(g.corp.clicks, 2)
  live(g, 'aryabhata_tech')
  const money = g.runner.credits
  exercise(g.emit('successfulTrace'))
  assert.equal(g.runner.credits, money - 1)
})

test('Sale of a product finds two copies; Executive Search finds Ibrahim who trashes only a named type', () => {
  const g = fixture()
  g.corp.clicks = 3
  g.corp.credits = 15
  const a = add(g, 'ice_wall', 'deck'),
    b = add(g, 'ice_wall', 'deck')
  exercise(g.play(add(g, 'localized_product_line')), d => pick(d, a, b))
  assert.ok(a.zone === 'hand' && b.zone === 'hand')
  const firm = live(g, 'executive_search_firm'),
    salem = add(g, 'ibrahim_salem', 'deck')
  use(g, firm, d => pick(d, salem))
  assert.equal(salem.zone, 'hand')
  exercise(g.install(salem, 'new'))
  scored(g, 'hostile_takeover')
  scored(g, 'hostile_takeover')
  exercise(g.rez(salem))
  const q = add(g, 'sure_gamble')
  add(g, 'sure_gamble')
  exercise(g.emit('turnStart'), d => pick(d, 'Event', q))
  assert.equal(q.zone, 'discard')
  exercise(g.play(add(g, 'salems_hospitality')), d => pick(d, /Sure Gamble/))
  assert.ok(!g.runner.hand.some(t => t.id === 'sure_gamble'))
})

test('Virtual Tour forces a paid trash only while installed and affordable. RecStudio has two slots', () => {
  const g = fixture(),
    tour = install(g, 'mumbad_virtual_tour', 'new')
  g.runner.credits = 0
  exercise(g.access(tour))
  assert.equal(tour.zone, 'installed')
  g.runner.credits = 5
  exercise(g.access(tour), pass)
  assert.equal(tour.zone, 'discard')
  const studio = live(g, 'full_immersion_recstudio'),
    site = 'host/' + studio.uid
  const t = install(g, 'hostile_takeover', site)
  install(g, 'mumba_temple', site)
  assert.ok(!g.destinations(add(g, 'mumba_temple')).some(s => 'hostUid' in s && s.hostUid === studio.uid))
  assert.equal(g.mod('trashCost', studio), 6)
  assert.equal(t.host, studio)
})

test('Harishchandra shows the grip only while tagged, when Zealous Judge can be rezzed', () => {
  const g = fixture(true)
  identity(g, 'harishchandra_ent_where_youre_the_star')
  const j = install(g, 'zealous_judge', 'new')
  assert.ok(!canRez(g, j))
  assert.ok(g.project('corp').runner.hand.every(f => !f.id))
  g.runner.tags = 1
  g.corp.clicks = 2
  exercise(g.rez(j, Infinity))
  use(g, j)
  assert.equal(g.runner.tags, 2)
  assert.ok(g.project('corp').runner.hand.every(f => f.id))
})

test('Exchange of Information swaps agendas; Voter Intimidation can remove a resource', () => {
  const g = fixture()
  g.runner.tags = 1
  g.corp.credits = 12
  const a = scored(g, 'hostile_takeover'),
    b = add(g, 'project_atlas')
  scored(g, 'hostile_takeover')
  g.addToScore(b, 'runner')
  g.addToScore(add(g, 'hostile_takeover'), 'runner')
  exercise(g.play(add(g, 'exchange_of_information')), d => pick(d, a, b))
  assert.ok(g.corp.scored.includes(b))
  const kati = install(g, 'kati_jones')
  install(g, 'daily_casts')
  exercise(g.play(add(g, 'voter_intimidation')), d => pick(d, kati, d.side === 'corp' ? /^1/ : /^0/))
  assert.equal(kati.zone, 'discard')
})

test('Subcontract resolves one operation before offering the next, before Election Day redraws HQ', () => {
  const g = fixture()
  for (const q of [...g.corp.hand]) g.move(q, 'deck')
  add(g, 'ice_wall')
  const op = add(g, 'subcontract'),
    b = add(g, 'hedge_fund'),
    a = add(g, 'lateral_growth')
  g.runner.tags = 1
  g.corp.credits = 12
  start(g)
  step(g, 'play', op)
  for (let i = 0; i < 8 && op.zone !== 'discard'; i++) {
    const v = g.project(g.project('corp').decision)
    const q =
      v.actions.find(o => o.card === a.uid) ??
      v.actions.find(o => o.card === b.uid) ??
      v.actions.find(o => o.label === 'Decline') ??
      v.actions[0]
    g.apply(v.side, q.key)
  }
  exercise(g.play(add(g, 'election_day')))
  assert.equal(g.corp.hand.length, 5)
  assert.equal(b.zone, 'discard')
})

test('Museum leaves R&D alone when declined or when Archives is empty', () => {
  const g = fixture()
  live(g, 'museum_of_history')
  const order = g.corp.deck.map(t => t.uid)
  exercise(g.emit('turnStart'))
  assert.deepEqual(
    g.corp.deck.map(t => t.uid),
    order,
  )
  const target = add(g, 'hostile_takeover', 'discard')
  exercise(g.emit('turnStart'), pass)
  assert.deepEqual(
    g.corp.deck.map(t => t.uid),
    order,
  )
  assert.equal(target.zone, 'discard')
})

test('NRDB 34 · Jeeves cannot count clicks spent before it was rezzed', () => {
  const g = fixture()
  const asset = install(g, 'jeeves_model_bioroids')
  start(g)
  step(g, 'credit')
  step(g, 'rez', asset)
  step(g, 'credit')
  step(g, 'credit')
  assert.equal(g.corp.clicks, 0)
})

test('NRDB 135 · Imp must trash an installed Virtual Tour even when the Runner cannot afford its printed trash cost', () => {
  const g = fixture(),
    tour = install(g, 'mumbad_virtual_tour', 'new'),
    imp = add(g, 'imp')
  exercise(g.install(imp))
  g.runner.credits = 0
  exercise(g.access(tour), pass)
  assert.equal(tour.zone, 'discard')
  assert.equal(imp.counters.virus, 1)
})
