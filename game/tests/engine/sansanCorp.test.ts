import assert from 'node:assert/strict'
import test from 'node:test'
import { add, exercise, fixture, identity, install, live, pass, pick, run, scored, start, step, use } from '../rulings/corpRulingsHelpers.ts'
import { canRez, rezFee } from '../../engine/rez.ts'
import { registry } from '../../registry.ts'

test('Remote grids affect the root, while Brain-Taping discounts only Bioroid ice', () => {
  const g = fixture()
  const site = live(g, 'breaker_bay_grid').server!
  const investor = install(g, 'capital_investors', site)
  const ice = install(g, 'viktor_1_0', site)
  assert.equal(rezFee(g, investor), 0)
  assert.equal(rezFee(g, ice), 3)
  live(g, 'brain_taping_warehouse')
  g.runner.clicks = 2
  assert.equal(rezFee(g, ice), 1)
  exercise(g.rez(investor))
  g.corp.clicks = 3
  const before = g.corp.credits
  use(g, investor)
  live(g, 'oaktown_grid', site)
  assert.equal(g.mod('trashCost', investor), 3)
  assert.equal(g.mod('trashCost', ice), 0)
  live(g, 'expo_grid', site)
  exercise(g.emit('turnStart'))
  assert.equal(g.corp.credits, before + 3)
})

test('Cybernetics adjusts both hand sizes and Valley Grid counts each full break', () => {
  const g = fixture()
  identity(g, 'cybernetics_division_humanity_upgraded')
  live(g, 'cybernetics_court')
  live(g, 'valley_grid', 'rd')
  const wall = live(g, 'ice_wall', 'rd')
  run(g).ice = wall
  exercise(g.emit('fullBreak'))
  assert.equal(g.handSize('corp'), 8)
  assert.equal(g.handSize('runner'), 3)
  live(g, 'underway_grid', 'rd')
  assert.equal(g.mod('noExpose', wall), 1)
  assert.equal(g.mod('noBypass', wall), 1)
})

test('Blacklist blocks recycling and heap installs, while Student Loans taxes repeat events', () => {
  const g = fixture()
  const lock = live(g, 'blacklist')
  live(g, 'student_loans')
  const ev = add(g, 'sure_gamble', 'discard'), prog = add(g, 'mimic', 'discard')
  g.runner.credits = 10
  assert.equal(g.playCost(add(g, 'sure_gamble')), 7)
  assert.ok(!g.canPlay(ev))
  assert.ok(!g.canInstall(prog))
  g.move(ev, 'deck')
  assert.equal(ev.zone, 'discard')
  exercise(g.trash(lock))
  assert.ok(g.canInstall(prog))
})

test('Tech Startup finds a new asset; Team Sponsorship can reinstall the consumed startup', () => {
  const g = fixture()
  const t = live(g, 'tech_startup')
  const next = add(g, 'team_sponsorship', 'deck')
  exercise(g.emit('turnStart'), d => pick(d, 'Yes', next, /New/))
  assert.equal(t.zone, 'discard')
  exercise(g.rez(next, Infinity))
  exercise(g.emit('score'), d => pick(d, t, /New/))
  assert.equal(t.zone, 'installed')
})

test('Recruiting Trip selects distinct Sysops and pays X', () => {
  const g = fixture()
  const a = add(g, 'marcus_batty', 'deck'), b = add(g, 'marcus_batty', 'deck'), c = add(g, 'ryon_knight', 'deck')
  g.corp.credits = 6
  exercise(g.play(add(g, 'recruiting_trip')), d => pick(d, /^2/, a, b, c))
  assert.equal(g.corp.credits, 4)
  assert.deepEqual([a.zone, b.zone, c.zone], ['hand','deck','hand'])
})

test('Corporate Town forfeits an agenda to rez and its resource trash ignores protection', () => {
  const g = fixture()
  const t = install(g, 'corporate_town', 'new')
  assert.ok(!canRez(g, t))
  const a = scored(g, 'hostile_takeover')
  scored(g, 'hostile_takeover')
  exercise(g.rez(t), d => pick(d, a))
  const r = install(g, 'kati_jones')
  install(g, 'fall_guy')
  exercise(g.emit('turnStart'), d => pick(d, r))
  assert.equal(r.zone, 'discard')
})

test('Ryon Knight checks remaining clicks, and Defective Brainchips increases only the first core hit', () => {
  const g = fixture()
  exercise(g.play(add(g, 'defective_brainchips')))
  const knight = live(g, 'ryon_knight', 'rd')
  run(g)
  g.runner.clicks = 1
  assert.ok(!registry[knight.id].abilities!(g, knight, 'corp', 'action').length)
  g.runner.clicks = 0
  use(g, knight)
  exercise(g.damage(1, 'core', g.corp.identity))
  assert.equal(g.runner.core, 3)
})

test('Advancement survives paying Test Ground, Allele Repression and Exposé as trash costs', () => {
  const g = fixture()
  const ground = live(g, 'test_ground'), a = live(g, 'ice_wall', 'rd'), b = live(g, 'ice_wall', 'hq')
  ground.counters.advancement = 2
  use(g, ground, d => pick(d, a, b))
  assert.ok(!a.rezzed && !b.rezzed)
  const allele = live(g, 'allele_repression')
  const from = g.corp.hand[0]
  allele.counters.advancement = 1
  use(g, allele, d => pick(d, from, ground))
  assert.deepEqual([ground.zone, from.zone], ['hand','discard'])
  const exp = live(g, 'expose')
  exercise(g.badPublicity(3))
  exp.counters.advancement = 2
  use(g, exp)
  assert.equal(g.corp.badPub, 1)
})

test('Batty resolves a chosen subroutine following unequal bids', () => {
  const g = fixture()
  const batty = live(g, 'marcus_batty', 'rd')
  const wall = live(g, 'ice_wall', 'rd')
  live(g, 'data_raven', 'rd')
  const r = run(g)
  use(g, batty, d => pick(d, wall, d.side === 'corp' ? /^1/ : /^0/))
  assert.ok(r.ended)
})

test('Batty can fire either Tithe subroutine without resolving the other', () => {
  for (const index of [0, 1]) {
    const g = fixture(), batty = live(g, 'marcus_batty', 'rd')
    const ice = live(g, 'tithe', 'rd')
    run(g)
    const credits = g.corp.credits
    use(g, batty, d => d.prompt?.startsWith('Choose a subroutine') ? index :
      pick(d, ice, d.side === 'corp' ? /^1/ : /^0/))
    assert.deepEqual([g.runner.hand.length, g.corp.credits], [4 + index, credits - 1 + index])
  }
})

test('Early Premiere completes Contract Killer and Ronald Five punishes his own trash', () => {
  const g = fixture()
  const t = live(g, 'contract_killer')
  live(g, 'early_premiere')
  t.counters.advancement = 1
  const credits = g.corp.credits
  exercise(g.emit('turnStart'), d => pick(d,t))
  assert.equal(t.counters.advancement, 2)
  assert.equal(g.corp.credits, credits - 1)
  const kati = install(g, 'kati_jones')
  install(g, 'daily_casts')
  g.corp.clicks = 2
  use(g, t, d => pick(d, /connection/, kati))
  assert.equal(kati.zone, 'discard')
  const ron = live(g, 'ronald_five')
  g.runner.clicks = 2
  exercise(g.trashMany([ron], 'runner'))
  assert.equal(g.runner.clicks, 1)
})

test('A declined offer scores a point; Back Channels converts all counters before trashing', () => {
  const g = fixture()
  exercise(g.play(add(g, 'an_offer_you_cant_refuse')), pass)
  assert.equal(g.corp.scored[0].marks.bonusPoints, 1)
  const t = install(g, 'hostile_takeover', 'new')
  install(g, 'ice_wall','hq')
  t.counters.advancement = 3
  const before = g.corp.credits
  exercise(g.play(add(g, 'back_channels')), d => pick(d,t))
  assert.equal(g.corp.credits, before+9)
  assert.equal(t.zone, 'discard')
})

test('Casting Call installs faceup and its tags resolve even if Old Hollywood prohibits stealing', () => {
  const g = fixture()
  const a = add(g, 'hostile_takeover')
  const cast = add(g, 'casting_call')
  start(g)
  step(g, 'play', cast)
  for (let i = 0; i < 4 && a.zone !== 'installed'; i++) {
    const v = g.project(g.project('corp').decision)
    const o = v.actions.find(q => q.card === a.uid || q.server === 'new')!
    g.apply(v.side, o.key)
  }
  assert.equal(a.faceup, true)
  assert.equal(cast.host, a)
  live(g, 'old_hollywood_grid', a.server!)
  exercise(g.access(a))
  assert.equal(g.runner.tags, 2)
  assert.equal(g.runner.points, 0)
})

test('Franchise City scores on agenda access, Predictive Algorithm taxes stealing and Haarpsichord stops another', () => {
  const g = fixture()
  identity(g, 'haarpsichord_studios_entertainment_unleashed')
  live(g, 'franchise_city')
  exercise(g.play(add(g, 'predictive_algorithm')))
  g.runner.credits = 2
  exercise(g.access(add(g, 'hostile_takeover','deck')), d => pick(d, /Steal/))
  assert.equal(g.corp.points, 1)
  assert.equal(g.runner.credits, 0)
  exercise(g.access(add(g, 'hostile_takeover')))
  assert.equal(g.runner.points, 1)
  const before = g.corp.credits
  exercise(g.access(add(g, 'product_placement')), pass)
  exercise(g.access(add(g, 'product_placement', 'discard')), pass)
  assert.equal(g.corp.credits, before+2)
})

test('Chronos chooses one card of the first net hit; Genetics Pavilion caps only Runner-turn draws', () => {
  const g = fixture()
  const id = identity(g, 'chronos_protocol_selective_mind_mapping')
  const pickMe = add(g, 'sure_gamble')
  exercise(g.damage(2, 'net', id), d => pick(d, 'Yes', pickMe))
  assert.equal(pickMe.zone, 'discard')
  exercise(g.damage(1, 'net', id), () => assert.fail('Unexpected second choice'))
  live(g, 'genetics_pavilion')
  const n = g.runner.hand.length
  exercise(g.draw('runner', 3))
  assert.equal(g.runner.hand.length,n+3)
  g.active = 'runner'
  g.flags = {}
  exercise(g.draw('runner', 1))
  exercise(g.draw('runner', 3))
  assert.equal(g.runner.hand.length,n+5)
})

test('Worlds Plaza discounts and rezzes hosted Public Support, which scores after three turns', () => {
  const g = fixture()
  const plaza = live(g, 'worlds_plaza')
  g.corp.clicks = 3
  const target = add(g, 'public_support')
  add(g, 'capital_investors')
  const before = g.corp.credits
  use(g, plaza, d => pick(d, target))
  assert.equal(target.host, plaza)
  assert.equal(target.rezzed, true)
  assert.equal(g.corp.credits, before)
  for (let i = 0; i<3; i++) exercise(g.emit('turnStart'))
  assert.equal(target.zone, 'scored')
})
