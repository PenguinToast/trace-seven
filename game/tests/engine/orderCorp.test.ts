import assert from 'node:assert/strict'
import test from 'node:test'
import { add, agenda, exercise, fixture, identity, install, live, pass, pick, run, use } from '../rulings/corpRulingsHelpers.ts'

test('NRDB 21 · Gagarin charges before revealing a remote, but never for a central card', () => {
  const g = fixture()
  identity(g, 'gagarin_deep_space_expanding_the_horizon')
  const prize = install(g, 'hostile_takeover', 'new')
  g.runner.credits = 0
  exercise(g.access(prize))
  assert.equal(prize.zone, 'installed')
  exercise(g.access(add(g, 'hostile_takeover')))
  assert.equal(g.runner.points, 1)
  g.runner.credits = 1
  exercise(g.access(prize), pass)
  assert.equal(prize.zone, 'installed')
  exercise(g.access(prize))
  assert.equal(g.runner.points, 2)
  assert.equal(g.runner.credits, 0)
})

test('Argus tags on a steal and The Board reduces each agenda until trashed during access', () => {
  const g = fixture()
  identity(g, 'argus_security_protection_guaranteed')
  const board = live(g, 'the_board')
  const traffic = add(g, 'traffic_accident')
  g.runner.credits = 9
  for (let i = 0; i < 2; i++) {
    assert.ok(!g.canPlay(traffic))
    exercise(g.access(add(g, 'hostile_takeover')))
  }
  assert.equal(g.runner.points, 0)
  const grip = g.runner.hand.length
  exercise(g.play(traffic))
  assert.equal(g.runner.hand.length, grip - 2)
  exercise(g.access(board), d => pick(d, /Trash/))
  assert.equal(g.runner.points, 4)
})

test('Titan adds an agenda counter even to Hostile Takeover, which Yale can spend', () => {
  const g = fixture()
  identity(g, 'titan_transnational_investing_in_your_future')
  const a = agenda(g, 'hostile_takeover')
  const mark = live(g, 'mark_yale')
  exercise(g.score(a), d => pick(d, 'Yes'))
  const credits = g.corp.credits
  assert.equal(a.counters.agenda, 1)
  use(g, mark, d => pick(d, a), 1)
  assert.equal(g.corp.credits, credits + 3)
  assert.equal(a.counters.agenda, 0)
})

test('Space Camp works in Archives, then Constellation moves a real counter between ice', () => {
  const g = fixture()
  live(g, 'constellation_protocol')
  const a = install(g, 'ice_wall', 'rd')
  const b = install(g, 'ice_wall', 'hq')
  exercise(g.access(add(g, 'space_camp', 'discard')), d => pick(d, a))
  exercise(g.emit('turnStart'), d => pick(d, a, b))
  assert.equal(a.counters.advancement, 0)
  assert.equal(b.counters.advancement, 1)
})

test('Local technicians fund new ice and Patch and Sub Boost modify only their host', () => {
  const g = fixture()
  const team = live(g, 'dedicated_technician_team', 'rd')
  const wall = live(g, 'ice_wall', 'rd')
  const v = add(g, 'viktor_1_0')
  g.corp.credits = 0
  exercise(g.install(v, 'rd'), pass)
  assert.equal(team.counters.credit, 1)
  assert.equal(wall.zone, 'installed')
  exercise(g.rez(v, Infinity))
  const strength = g.strength(v)
  g.corp.credits = 8
  exercise(g.play(add(g, 'patch')), d => pick(d, v))
  exercise(g.play(add(g, 'sub_boost')), d => pick(d, v))
  assert.equal(g.strength(v), strength + 2)
  assert.equal(g.subs(v).length, 3)
  assert.ok(g.subtype(v, 'barrier'))
  assert.equal(g.subs(wall).length, 1)
})

test('The Twins consume a matching HQ copy to encounter the ice again', () => {
  const g = fixture()
  live(g, 'the_twins', 'rd')
  const wall = live(g, 'ice_wall', 'rd')
  const copy = add(g, 'ice_wall')
  const r = run(g)
  r.phase = 'movement'
  exercise(g.emit('passIce', wall), d => d.side === 'corp' ? pick(d, copy) : pass(d))
  assert.equal(copy.zone, 'discard')
  assert.ok(r.ended)
})

test('Housekeeping fires once per turn and Cyberdex purges on access or paid self-trash', () => {
  const g = fixture()
  exercise(g.play(add(g, 'housekeeping')))
  const grip = g.runner.hand.length
  const discarded = g.runner.hand[1]
  const d = add(g, 'datasucker')
  exercise(g.install(d, undefined, Infinity), q => pick(q, discarded))
  assert.equal(discarded.zone, 'discard')
  install(g, 'mimic')
  assert.equal(g.runner.hand.length, grip - 1)
  d.counters.virus = 2
  const suite = live(g, 'cyberdex_virus_suite')
  exercise(g.access(suite), q => q.side === 'corp' ? pick(q, 'Yes') : pass(q))
  assert.equal(d.counters.virus || 0, 0)
  d.counters.virus = 3
  use(g, suite)
  assert.equal(suite.zone, 'discard')
  assert.equal(d.counters.virus || 0, 0)
})
