import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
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
