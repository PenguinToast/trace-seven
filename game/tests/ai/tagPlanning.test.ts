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

test('Use Melange to build a reserve before paying for SanSan and a scoring turn', () => {
  const m = fixture('nbn_making_news')
  m['lists'].corp = { ...m['lists'].corp, psychographics: 2, astroscript_pilot_program: 2,
    melange_mining_corp: 2, tollbooth: 3, sansan_city_grid: 1 }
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

test('The Corp covers a flooded HQ with Tollbooth even when a tag-only layer is in place', () => {
  const m = fixture('nbn_making_news')
  m['lists'].corp = { psychographics: 2, astroscript_pilot_program: 2, melange_mining_corp: 2,
    tollbooth: 3, priority_requisition: 3, matrix_analyzer: 3 }
  const matrix = put(m, 'matrix_analyzer', 'hq')
  const toll = add(m, 'tollbooth')
  for (let i = 0; i < 3; i++) add(m, 'priority_requisition')
  m.corp.credits = 7
  turn(m)
  assert.equal(toll.server, matrix.server)
  assert.ok(m.corp.credits >= 8)
})

test('A diversion to R&D cannot make the scoring remote’s Tollbooth unaffordable', () => {
  const m = fixture('nbn_making_news')
  m['lists'].corp = { psychographics: 2, astroscript_pilot_program: 2, melange_mining_corp: 2,
    tollbooth: 3, hunter: 2 }
  const toll = put(m, 'tollbooth', 'new')
  put(m, 'astroscript_pilot_program', toll.server!)
  const hunter = put(m, 'hunter', 'rd')
  m.corp.credits = 8
  play(m.makeRun('rd'), hardPilot(m, 'corp'))
  assert.equal(hunter.rezzed, false)
  play(m.makeRun(toll.server!), hardPilot(m, 'corp'))
  assert.equal(toll.rezzed, true)
  assert.equal(m.runner.scored.length, 0)
})
