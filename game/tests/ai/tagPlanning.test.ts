import assert from 'node:assert/strict'
import test from 'node:test'
import type { Match } from '../../engine.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

function turn(m: Match, clicks = 3) {
  m.active = 'corp'
  m.corp.clicks = clicks
  play(m['actionPhase']('corp', m.corp), hardPilot(m, 'corp', { sure_gamble: 3 }))
  m.turn++
  m.serial += 2
}

test('The Corp stages SanSan, scores AstroScript, then combines both discounts on a four-advance agenda', () => {
  const m = fixture('nbn_making_news')
  m.corp.credits = 5
  add(m, 'hedge_fund')
  const grid = add(m, 'sansan_city_grid')
  const astro = add(m, 'astroscript_pilot_program')
  const next = add(m, 'private_security_force')
  turn(m)
  assert.equal(grid.zone, 'installed')
  assert.equal(astro.zone, 'hand')
  turn(m)
  assert.ok(grid.rezzed)
  assert.ok(m.corp.scored.includes(astro))
  assert.equal(astro.counters.agenda, 1)
  assert.equal(next.zone, 'hand')
  turn(m)
  assert.ok(m.corp.scored.includes(next))
  assert.equal(astro.counters.agenda, 0)
})

test('Use the grid to keep one click for Closed Accounts before Breaking News tags expire', () => {
  const m = fixture('nbn_making_news')
  put(m, 'sansan_city_grid', 'new')
  const agenda = add(m, 'breaking_news')
  add(m, 'closed_accounts')
  m.corp.credits = 8
  turn(m)
  assert.ok(m.corp.scored.includes(agenda))
  assert.equal(m.runner.credits, 0)
})

test('Stored Data Raven tags can pay for a Psychographics score using only the counters needed', () => {
  const m = fixture('nbn_making_news')
  const raven = rez(m, 'data_raven', 'hq')
  raven.counters.power = 3
  m.runner.tags = 1
  m.corp.credits = 3
  const agenda = add(m, 'astroscript_pilot_program')
  add(m, 'psychographics')
  turn(m, 2)
  assert.ok(m.corp.scored.includes(agenda))
  assert.equal(raven.counters.power, 1)
})

test('The Corp saves Data Raven for its own turn and cashes in only the missing tags for BOOM!', () => {
  const m = fixture()
  const raven = rez(m, 'data_raven', 'rd')
  raven.counters.power = 3
  add(m, 'boom')
  for (let i = 0; i < 5; i++) add(m, 'sure_gamble')
  play(m.window('response'), hardPilot(m, 'corp'))
  assert.equal(m.runner.tags, 0)
  assert.throws(() => turn(m), () => m.winner === 'corp')
  assert.equal(raven.counters.power, 1)
})

test('Midseason bids for complete Beale points and keeps enough cash for Psychographics', () => {
  const m = fixture('new_angeles_sol_your_news')
  m.flags.lastSteal = 1
  m.corp.credits = 19
  m.runner.credits = 6
  const beale = add(m, 'project_beale')
  add(m, 'psychographics')
  add(m, 'midseason_replacements')
  m.active = 'corp'
  m.corp.clicks = 3
  const corp = hardPilot(m, 'corp')
  const runner = hardPilot(m, 'runner')
  play(m['actionPhase']('corp', m.corp), d => d.side === 'corp' ? corp(d) : runner(d))
  assert.ok(m.corp.scored.includes(beale))
  assert.equal(beale.counters.agenda, 2)
  assert.equal(m.corp.credits, 0)
})

test('Keep both scored agendas until 24/7 can replay Breaking News and BOOM! in the same turn', () => {
  const m = fixture('sync_everything_everywhere')
  m.active = 'corp'
  for (const id of ['project_beale', 'breaking_news']) {
    const agenda = put(m, id, 'new')
    agenda.counters.advancement = 3
    play(m.score(agenda), hardPilot(m, 'corp'))
  }
  m.runner.tags = 0
  for (let i = 0; i < 5; i++) add(m, 'sure_gamble')
  m.corp.credits = 2
  add(m, 'closed_accounts')
  add(m, 'boom')
  const cycle = add(m, '24_7_news_cycle')
  turn(m, 2)
  assert.equal(cycle.zone, 'hand')
  assert.equal(m.corp.credits, 4)
  assert.throws(() => turn(m), () => m.winner === 'corp')
  assert.deepEqual(m.corp.scored.map(t => t.id), ['breaking_news'])
})

test('Use a mine to keep an expensive central ice funded and still pay for a score next turn', () => {
  const m = fixture('nbn_making_news')
  const melange = put(m, 'melange_mining_corp', 'new')
  const grid = put(m, 'sansan_city_grid', 'new')
  put(m, 'tollbooth', 'rd')
  const astro = add(m, 'astroscript_pilot_program')
  m.corp.credits = 7
  turn(m)
  assert.ok(melange.rezzed)
  assert.equal(m.corp.credits, 13)
  turn(m)
  assert.ok(grid.rezzed)
  assert.ok(m.corp.scored.includes(astro))
})

test('Fund real protection for a flooded HQ even with a tag-only layer in place', () => {
  for (const [trace, wall, cost] of [
    ['matrix_analyzer', 'tollbooth', 8], ['gutenberg', 'wall_of_static', 3],
  ] as const) {
    const m = fixture('nbn_making_news')
    const inner = put(m, trace, 'hq')
    const stop = add(m, wall)
    for (let i = 0; i < 3; i++) add(m, 'priority_requisition')
    m.corp.credits = cost - 1
    turn(m)
    assert.equal(stop.server, inner.server)
    assert.ok(m.corp.credits >= cost)
  }
})

test('A diversion to R&D cannot strand a payable stop on the scoring remote', () => {
  for (const [outer, wall, cost] of [
    ['hunter', 'tollbooth', 8], ['gutenberg', 'enigma', 3],
    ['neural_katana', 'tollbooth', 8], ['ice_wall', 'enigma', 3],
  ] as const) {
    const m = fixture('nbn_making_news')
    const stop = put(m, wall, 'new')
    put(m, 'project_beale', stop.server!)
    const tooDear = put(m, 'janus_1_0', stop.server!)
    const soft = put(m, outer, 'rd')
    for (let i = 0; i < 5; i++) add(m, 'sure_gamble')
    put(m, 'corroder')
    m.corp.credits = cost
    play(m.makeRun('rd'), hardPilot(m, 'corp'))
    assert.equal(soft.rezzed, false, outer)
    play(m.makeRun(stop.server!), hardPilot(m, 'corp'))
    assert.equal(stop.rezzed, true)
    assert.equal(tooDear.rezzed, false)
    assert.equal(m.runner.scored.length, 0)
  }
})

test('Either guaranteed transaction pays for a new central stop without sacrificing it to a cheaper layer', () => {
  for (const id of ['hedge_fund', 'sweeps_week']) {
    const m = fixture()
    put(m, 'hunter', 'hq')
    for (let i = 0; i < 5; i++) add(m, 'sure_gamble')
    for (let i = 0; i < 3; i++) add(m, 'priority_requisition')
    add(m, id)
    const ice = add(m, 'tollbooth')
    m.corp.credits = 5
    turn(m, 2)
    assert.equal(ice.server, 'hq')
    assert.equal(m.corp.credits, 8)
  }
})

test('A score replay can use a one-tag agenda and split lethal damage over two operations', () => {
  const m = fixture('nbn_making_news')
  const headline = add(m, 'tomorrows_headline')
  m.addToScore(headline, 'corp')
  m.addToScore(add(m, 'project_beale'), 'corp')
  m.corp.credits = 6
  m.runner.tags = 0
  for (let i = 0; i < 5; i++) add(m, 'sure_gamble')
  add(m, '24_7_news_cycle')
  add(m, 'scorched_earth')
  add(m, 'scorched_earth')
  assert.throws(() => turn(m), () => m.winner === 'corp')
  assert.deepEqual(m.corp.scored, [headline])
})

test('Either stored tags or a saved agenda counter can pair with a facedown grid for an immediate score', () => {
  for (const power of [false, true]) {
    const m = fixture('nbn_making_news')
    const grid = put(m, 'sansan_city_grid', 'new')
    const agenda = add(m, 'corporate_sales_team')
    if (power) {
      const raven = rez(m, 'data_raven', 'rd')
      raven.counters.power = 2
      add(m, 'psychographics')
    } else {
      const scored = add(m, 'astroscript_pilot_program')
      m.addToScore(scored, 'corp')
      scored.counters.agenda = 1
    }
    m.corp.credits = power ? 9 : 8
    turn(m)
    assert.ok(m.corp.scored.includes(agenda))
    assert.equal(grid.rezzed, true)
  }
})

test('A tagging operation can replace stored power counters for a score in three clicks', () => {
  const m = fixture('nbn_making_news')
  const agenda = add(m, 'project_beale')
  const tags = add(m, 'big_brother')
  add(m, 'psychographics')
  m.corp.credits = 3
  m.runner.tags = 1
  turn(m)
  assert.ok(m.corp.scored.includes(agenda))
  assert.equal(tags.zone, 'discard')
  assert.equal(m.corp.credits, 0)
})

test('The Corp cannot spend a scored ability after forfeiting its only copy for a tag', () => {
  const m = fixture('nbn_making_news')
  m.addToScore(add(m, 'private_security_force'), 'corp')
  m.addToScore(add(m, 'tomorrows_headline'), 'corp')
  for (let i = 0; i < 4; i++) add(m, 'sure_gamble')
  const cycle = add(m, '24_7_news_cycle')
  add(m, 'scorched_earth')
  turn(m)
  assert.equal(cycle.zone, 'hand')
  assert.equal(m.corp.scored.length, 2)
})
