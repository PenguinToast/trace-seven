import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { extraVirusAccess } from '../../ai/runner/grinder.ts'
import { historicalRig } from '../../ai/runner/historical.ts'
import { add, fixture, play, put, rez, use } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

const grinder = { hostile_infrastructure: 2, bio_ethics_association: 2, neural_emp: 3, shock: 2 }
function turn(g: ReturnType<typeof fixture>, list: Record<string, number> = grinder) {
  g['current'] = { side: 'runner', phase: 'action', options: g['clickActions']('runner') }
  return rank(context(g.project('runner'), 'hard', {}, list))!.action
}

test('Hostile Infrastructure counts its own trash and the hit from a second copy', () => {
  const g = fixture('jinteki_potential_unleashed')
  const p = rez(g, 'hostile_infrastructure', 'new')
  rez(g, 'hostile_infrastructure', 'new')
  add(g, 'sure_gamble')
  const pilot = hardPilot(g, 'runner', grinder)
  play(g.access(p), pilot)
  assert.equal(p.zone, 'installed')
  add(g, 'diesel')
  play(g.access(p), pilot)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.runner.deck.length, 6)
})

test('Intercept a damage engine on HQ while there is no retaliation for trashing it', () => {
  const g = fixture('jinteki_potential_unleashed')
  const engine = add(g, 'hostile_infrastructure')
  g.runner.credits = 8
  play(g.access(engine), hardPilot(g, 'runner', { ...grinder, fetal_ai: 2 }))
  assert.equal(engine.zone, 'discard')
  assert.equal(g.runner.credits, 3)
  assert.equal(g.runner.deck.length, 8)
})

test('An empty Film Critic removes the grip cost before an expensive multiaccess', () => {
  const g = fixture('palana_foods_sustainable_growth')
  add(g, 'film_critic')
  add(g, 'the_makers_eye')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  const list = { obokata_protocol: 2, snare: 2, hedge_fund: 4 }
  const action = turn(g, list)
  assert.equal(action.id, 'film_critic')
  const critic = g.runner.hand.find(f => f.id === action.id)!
  play(g.install(critic))
  const agenda = add(g, 'obokata_protocol')
  play(g.access(agenda), hardPilot(g, 'runner', list))
  assert.equal(agenda.host, critic)
  assert.equal(g.runner.hand.length, 4)
})

test('An available agenda host covers voluntary steal damage but not later access damage', () => {
  const g = fixture('jinteki_personal_evolution')
  const host = put(g, 'film_critic')
  put(g, 'medium')
  g.runner.clicks = 0
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  const list = { obokata_protocol: 2, fetal_ai: 2, hedge_fund: 4 }
  function extra(n: number, suppressed = false) {
    const v = g.project('runner')
    if (suppressed) v.rig.find(f => f.uid === host.uid)!.suppressed = { source: 'test', until: 'run' }
    return extraVirusAccess({ ...context(v, 'hard', {}, list), rd: ['obokata_protocol'] }, 'medium', n)
  }
  assert.ok(extra(1) > 0)
  assert.ok(extra(3) < 0) // Keep two cards for Fetal AI's on-access hit.
  assert.ok(extra(1, true) < 0)
  const agenda = add(g, 'obokata_protocol')
  play(g.access(agenda), hardPilot(g, 'runner', list))
  assert.equal(agenda.host, host)
  assert.ok(extra(1) < 0)
})

test('A server steal fee makes an agenda host more useful than mandatory access damage alone', () => {
  const g = fixture()
  const value = () => historicalRig(context(g.project('runner'), 'hard', {}, { city_works_project: 2 }), 'film_critic')!
  const ordinary = value()
  rez(g, 'red_herrings', 'rd')
  assert.ok(value() > ordinary)
})

test('An ambush-heavy deck makes repeated Kakugo hits costly even outside a damage identity', () => {
  for (const hidden of ['snare', 'project_atlas']) {
    const g = fixture('blue_sun_powering_the_future')
    put(g, 'corroder')
    put(g, 'r_d_interface')
    rez(g, 'kakugo', 'rd')
    g.runner.credits = 4
    for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
    add(g, hidden)
    const list = { snare: 2, kakugo: 1, project_atlas: 3, hedge_fund: 4 }
    assert.equal(turn(g, list).server, 'hq')
  }
})

test('Replay a milled Levy with Same Old Thing instead of another payout', () => {
  const g = fixture('jinteki_potential_unleashed')
  const old = put(g, 'same_old_thing')
  for (let i = 0; i < 10; i++) add(g, 'sure_gamble', 'discard')
  const levy = add(g, 'levy_ar_lab_access', 'discard')
  g.runner.credits = 5
  g.runner.clicks = 2
  assert.equal(turn(g).id, old.id)
  use(g, old, 'action', hardPilot(g, 'runner', grinder))
  assert.ok(!g.runner.discard.includes(levy))
  assert.equal(g.runner.hand.length, 5)
  assert.ok(g.runner.deck.length >= 13)
})

test('Refill instead of taking the last click to install into two unprotected Bio-Ethics hits', () => {
  const g = fixture('jinteki_potential_unleashed')
  rez(g, 'bio_ethics_association', 'new')
  rez(g, 'bio_ethics_association', 'new')
  add(g, 'desperado')
  g.runner.clicks = 1
  g.runner.credits = 1
  assert.equal(turn(g).kind, 'draw')
})

test('A central attempt unlocks the advanced remote with enough clicks left to contest it', () => {
  function unlock(grid: boolean, stop = false) {
    const g = fixture(grid ? 'blue_sun_powering_the_future' : 'jinteki_replicating_perfection')
    const agenda = put(g, 'project_atlas', 'new')
    agenda.counters.advancement = 2
    if (grid) rez(g, 'off_the_grid', agenda.server)
    else rez(g, 'ice_wall', 'hq')
    if (stop) rez(g, 'ice_wall', 'archives')
    rez(g, 'ice_wall', 'rd')
    for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
    g.runner.clicks = 2
    const list = { project_atlas: 3, ice_wall: 2, hedge_fund: 8, off_the_grid: 1 }
    const first = turn(g, list)
    if (stop) assert.ok(['rd', 'hq', 'archives'].includes(first.server!))
    else assert.equal(first.server, grid ? 'hq' : 'archives')
    play(g.makeRun(first.server!), hardPilot(g, 'runner', list))
    g.runner.clicks = 1
    assert.equal(turn(g, list).server, agenda.server)
  }
  unlock(false)
  unlock(false, true)
  unlock(true)
})

test('Optional Obokata steal waits if Genetics Pavilion prevents rebuilding for Neural EMP', () => {
  for (const restricted of [false, true]) {
    const g = fixture('jinteki_potential_unleashed')
    if (restricted) rez(g, 'genetics_pavilion', 'new')
    play(g.draw('runner', 2))
    add(g, 'sure_gamble')
    add(g, 'sure_gamble')
    add(g, 'neural_emp')
    const card = put(g, 'obokata_protocol', 'new')
    g.runner.clicks = 2
    play(g.access(card), hardPilot(g, 'runner', { ...grinder, obokata_protocol: 3 }))
    assert.equal(card.zone, restricted ? 'installed' : 'scored')
  }
})

test('Whizzard pays Gagarin from the bank and spends recurring credits on Hostile Infrastructure', () => {
  const g = fixture('gagarin_deep_space_expanding_the_horizon', 'whizzard_master_gamer')
  const asset = rez(g, 'hostile_infrastructure', 'new')
  g.runner.identity.counters.credit = 3
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  const pool = asset.card.trash! - 3
  g.runner.credits = pool
  const list = { hostile_infrastructure: 3 }
  assert.notEqual(turn(g, list).server, asset.server)
  g.runner.credits++
  assert.equal(turn(g, list).server, asset.server)
  play(g.makeRun(asset.server!), hardPilot(g, 'runner', list))
  assert.equal(asset.zone, 'discard')
  assert.equal(g.runner.credits, 0)
})
