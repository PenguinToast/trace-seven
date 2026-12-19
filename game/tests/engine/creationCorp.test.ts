import assert from 'node:assert/strict'
import test from 'node:test'
import { canAdvance } from '../../engine/pieces.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { add, exercise, fixture, identity, install, live, pass, pick, run, start, step, use } from '../rulings/corpRulingsHelpers.ts'

test('Tyr’s Hand protects one selected arrow, delaying Efficiency Research until a full break', () => {
  const g = fixture()
  const ice = install(g, 'viktor_1_0', 'rd')
  const hand = install(g, 'tyrs_hand', 'rd')
  const research = add(g, 'bioroid_efficiency_research')
  exercise(g.play(research))
  assert.equal(research.host, ice)
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  exercise(g.breakSubs(ice, 2, true), d => pick(d, 'Yes', /end the run/i))
  assert.equal(hand.zone, 'discard')
  assert.equal(r.subs.filter(s => s.broken).length, 1)
  assert.equal(ice.rezzed, true)
  exercise(g.breakSubs(ice, 1, true))
  assert.equal(ice.rezzed, false)
  assert.equal(research.zone, 'discard')
})

test('Awakening Center installs a bioroid on the host and cleans it up even after an end-the-run', () => {
  const g = fixture()
  const center = live(g, 'awakening_center', 'rd')
  const ice = add(g, 'viktor_1_0')
  add(g, 'sure_gamble')
  g.corp.credits = 0
  exercise(g.install(ice, 'host/' + center.uid))
  assert.equal(ice.host, center)
  assert.ok(!ice.rezzed)
  const r = run(g)
  r.position = 0
  r.phase = 'approach-server'
  exercise(g.emit('approachServer'), d => d.side === 'corp' ? pick(d, ice) : pass(d))
  assert.ok(ice.rezzed)
  assert.ok(r.ended)
  exercise(g.emit('runEnd'))
  assert.equal(ice.zone, 'discard')
})

test('NEXT installs up to three ice at different servers before refilling HQ', () => {
  const g = fixture()
  identity(g, 'next_design_guarding_the_net')
  for (const card of g.corp.hand.slice()) g.move(card, 'deck')
  for (let i = 0; i < 4; i++) add(g, 'ice_wall')
  exercise(g.emit('setup'), d => pick(d, 'HQ', 'R&D', 'Archives', 'Ice Wall'))
  assert.equal(g.corp.hand.length, 5)
  assert.deepEqual(g.servers.map(s => s.ice.length), [1, 1, 1])
})

test('Levy and Alix monetize installs but installing ice ends Server Diagnostics', () => {
  const g = fixture()
  const alix = live(g, 'alix_t4lb07')
  const levy = live(g, 'levy_university')
  const diagnostics = live(g, 'server_diagnostics')
  const ice = add(g, 'ice_wall', 'deck')
  identity(g, 'cerebral_imaging_infinite_frontiers')
  g.corp.clicks = 2
  g.corp.credits = 4
  use(g, levy, d => pick(d, ice))
  exercise(g.install(ice, 'rd'))
  assert.equal(diagnostics.zone, 'discard')
  assert.equal(alix.counters.power, 3)
  use(g, alix)
  assert.equal(g.handSize('corp'), 9)
  const thomas = live(g, 'thomas_haas')
  thomas.counters.advancement = 2
  use(g, thomas)
  assert.equal(g.handSize('corp'), 13)
})

test('Arcology cannot advance while active, and Director Haas grants points only on access trash', () => {
  const g = fixture()
  const ai = install(g, 'haas_arcology_ai', 'new')
  assert.ok(canAdvance(ai))
  ai.counters.advancement = 2
  exercise(g.rez(ai, Infinity))
  assert.ok(!canAdvance(ai))
  g.serial = 1
  g.corp.clicks = 1
  use(g, ai)
  assert.equal(g.corp.clicks, 2)
  assert.equal(ai.counters.advancement, 1)
  const director = live(g, 'director_haas')
  assert.equal(g.mod('clicks'), 1)
  exercise(g.access(director), d => pick(d, /Trash/))
  assert.equal(g.runner.points, 2)
  const demo = add(g, 'successful_demonstration')
  g.flags.lastRuns = g.flags.lastSuccess = 1
  assert.ok(!g.canPlay(demo))
  g.flags.lastRuns++
  assert.ok(g.canPlay(demo))
})

test('Tyr’s Hand prevents a paid bioroid click break without refunding the click', () => {
  const g = fixture()
  live(g, 'viktor_1_0', 'rd')
  const hand = live(g, 'tyrs_hand', 'rd')
  g.active = 'runner'
  start(g)
  const rd = g.project('runner').actions.find(o => o.kind === 'run' && o.label === 'Run R&D')!
  g.apply('runner', rd.key)
  const clicks = g.runner.clicks
  step(g, 'runner-ability')
  step(g, 'choice')
  step(g, 'choice')
  assert.equal(g.runner.clicks, clicks - 1)
  assert.equal(g.run!.subs[0].broken, false)
  assert.equal(hand.zone, 'discard')
})
