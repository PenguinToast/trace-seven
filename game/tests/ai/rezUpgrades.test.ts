import test from 'node:test'
import assert from 'node:assert/strict'
import type { Memory } from '../../ai.ts'
import { add, fixture, next, play, put, rez, run } from '../rulings/rigCases.ts'
import { decision, window } from './rezPilot.ts'

test('Manegarm waits until after jack out and saves a second defense when the toll is unpayable', () => {
  for (const level of ['easy', 'medium', 'hard'] as const) {
    const m = fixture()
    const gate = put(m, 'manegarm_skunkworks', 'new')
    const spare = put(m, 'anoetic_void', gate.server)
    put(m, 'off_the_books', gate.server)
    add(m, 'hedge_fund')
    add(m, 'hedge_fund')
    m.runner.clicks = 1
    m.runner.credits = 4
    m.apply('corp', 'stop/initiation/able')
    play(m.makeRun(gate.server!), d => {
      const jack = d.options.findIndex(a => a.kind === 'jack-out')
      return jack >= 0 ? jack : decision(m, d, level)
    })
    assert.ok(!gate.rezzed)
    const memory: Memory = {}
    play(m.makeRun(gate.server!), d => decision(m, d, level, memory))
    assert.ok(gate.rezzed)
    assert.ok(!spare.rezzed)
    assert.ok(!m.flags.success)
  }
})

test('Void stays hidden without two payable cards and fires as soon as it can save the agenda', () => {
  const m = fixture()
  const gate = put(m, 'anoetic_void', 'new')
  const agenda = put(m, 'off_the_books', gate.server)
  const keep = add(m, 'send_a_message')
  add(m, 'hedge_fund')
  run(m, undefined, gate.server)
  window(m, 'approach-server')
  assert.ok(!gate.rezzed)
  add(m, 'palisade')
  m.corp.credits = 1
  window(m, 'approach-server')
  assert.ok(!gate.rezzed)
  m.run = undefined
  m.corp.credits = 2
  play(m.makeRun(gate.server!), d => decision(m, d))
  assert.ok(gate.rezzed)
  assert.equal(m.corp.credits, 0)
  assert.deepEqual(m.corp.hand, [keep])
  assert.equal(agenda.zone, 'installed')
})

test('Cayambe waits for a useful turn start and spreads the toll across the ice', () => {
  const m = fixture()
  const grid = put(m, 'cayambe_grid', 'new')
  m.active = 'corp'
  window(m, 'start-window')
  assert.ok(!grid.rezzed)
  const first = put(m, 'palisade', grid.server)
  const second = put(m, 'palisade', grid.server)
  window(m, 'response')
  assert.ok(!grid.rezzed)
  window(m, 'start-window')
  assert.ok(grid.rezzed)
  for (let i = 0; i < 2; i++) play(m.emit('turnStart'), d => decision(m, d))
  assert.equal(first.counters.advancement, 1)
  assert.equal(second.counters.advancement, 1)
})

test('Mitra opens priority before the approach trigger and funds the ice on this run', () => {
  const m = fixture()
  const mitra = put(m, 'mitra_aman', 'new')
  const wall = put(m, 'palisade', mitra.server)
  put(m, 'off_the_books', mitra.server)
  m.corp.credits = 0
  play(m.makeRun(mitra.server!), d => decision(m, d))
  assert.equal(mitra.zone, 'discard')
  assert.ok(wall.rezzed)
  assert.ok(!m.flags.success)
})

test('Vovô lowers the price before an ice rez, including one just outside the budget', () => {
  for (const bank of [2, 3]) {
    const m = fixture()
    const vovo = put(m, 'vovo_ozetti', 'new')
    const wall = put(m, 'palisade', vovo.server)
    put(m, 'off_the_books', vovo.server)
    m.corp.credits = bank
    play(m.makeRun(vovo.server!), d => decision(m, d))
    assert.ok(vovo.rezzed && wall.rezzed)
    assert.equal(m.corp.credits, bank - 2)
  }
})

test('Perfect Recall protects an agenda in another server using the matching HQ title', () => {
  const m = fixture()
  const recall = put(m, 'perfect_recall', 'hq')
  const agenda = put(m, 'off_the_books', 'new')
  add(m, 'off_the_books')
  add(m, 'send_a_message')
  play(m.makeRun(agenda.server!), d => decision(m, d))
  assert.ok(recall.rezzed)
  assert.equal(recall.counters.power, 0)
  assert.equal(agenda.zone, 'installed')
})

test('Mr. Hendrik works facedown while Angélique needs both a rez and two credits', () => {
  for (const id of ['mr_hendrik', 'angelique_garza_correa']) {
    const m = fixture()
    const card = put(m, id, 'new')
    add(m, 'sure_gamble')
    add(m, 'sure_gamble')
    m.runner.clicks = 0
    m.corp.credits = 2
    let revealed = false
    play(m.makeRun(card.server!), d => {
      revealed ||= card.rezzed
      return d.side === 'corp' ? decision(m, d) : next(d)
    })
    assert.equal(revealed, id === 'angelique_garza_correa')
    assert.equal(m.corp.credits, 0)
    assert.equal(m.runner.hand.length, revealed ? 0 : 1)
  }
})

test('Zato gets a smart stop before encountering already rezzed, breakable ice', () => {
  const m = fixture()
  m.goal = 7
  const grid = put(m, 'zato_city_grid', 'new')
  const wall = rez(m, 'palisade', grid.server)
  put(m, 'cleaver')
  put(m, 'off_the_books', grid.server)
  play(m.makeRun(grid.server!), d => decision(m, d))
  assert.ok(grid.rezzed)
  assert.equal(wall.zone, 'discard')
  assert.ok(!m.flags.success)
})

test('Reduced Service collects a toll next turn while preserving the ice budget', () => {
  const m = fixture()
  const gate = put(m, 'reduced_service', 'new')
  put(m, 'off_the_books', gate.server)
  const wall = put(m, 'palisade', gate.server)
  m.corp.credits = 5
  m.active = 'corp'
  window(m, 'end-window')
  assert.equal(gate.counters.power, 2)
  m.active = 'runner'
  const pool = m.runner.credits
  play(m.makeRun(gate.server!), d => decision(m, d))
  assert.equal(m.runner.credits, pool - 4)
  assert.ok(wall.rezzed && !m.flags.success)
})

test('The Red Room collects a score counter and saves it for a threatened server approach', () => {
  const m = fixture()
  const gate = put(m, 'the_red_room', 'hq')
  const agenda = put(m, 'off_the_books', 'new')
  m.active = 'corp'
  window(m, 'response')
  assert.ok(!gate.rezzed)
  agenda.counters.advancement = 3
  window(m, 'response')
  assert.equal(gate.counters.power, 1)
  m.active = 'runner'
  m.apply('corp', 'stop/initiation/able')
  const nextAgenda = put(m, 'off_the_books', 'new')
  let paidAt: string | undefined
  play(m.makeRun(nextAgenda.server!), d => {
    const i = decision(m, d)
    if (d.options[i].card === gate.uid) paidAt = d.window
    return i
  })
  assert.equal(paidAt, 'approach-server')
  assert.equal(gate.counters.power, 0)
  assert.ok(!m.flags.success)
})

test('Hype Machine banks the temporary discount after a steal on another server', () => {
  const m = fixture()
  const machine = put(m, 'hype_machine', 'new')
  const exposed = put(m, 'off_the_books', 'new')
  window(m, 'end-window')
  assert.ok(!machine.rezzed)
  play(m.makeRun(exposed.server!), d => decision(m, d))
  assert.equal(exposed.zone, 'scored')
  m.corp.credits = 0
  window(m, 'end-window')
  assert.ok(machine.rezzed)
})

test('Tranquility precedes the first install in its root, leaving an unused copy hidden', () => {
  const m = fixture()
  const home = put(m, 'tranquility_home_grid', 'new')
  const other = put(m, 'tranquility_home_grid', 'new')
  rez(m, 'palisade', home.server)
  m.serial++
  m.flags = {}
  m.active = 'corp'
  m.corp.clicks = 1
  m.corp.credits = 5
  const agenda = add(m, 'off_the_books')
  play(m['actionPhase']('corp', m.corp), d => decision(m, d))
  assert.equal(agenda.server, home.server)
  assert.ok(home.rezzed && !other.rezzed)
  assert.equal(m.corp.credits, 6)
})
