import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, play, put, rez, run } from '../rulings/rigCases.ts'
import { decision, window } from './rezPilot.ts'

test('Spin Doctor lets a flooded HQ discard surplus agendas and protects them on an Archives run', () => {
  for (const waiting of [0, 1, 2]) {
    const g = fixture()
    g.active = 'corp'
    rez(g, 'spin_doctor', 'new')
    for (let i = 0; i < waiting; i++) add(g, 'offworld_office', 'discard')
    const keep = add(g, 'false_lead')
    const long = [add(g, 'send_a_message'), add(g, 'send_a_message')]
    for (let i = 0; i < 3; i++) add(g, 'hedge_fund')
    play(g['endTurn']('corp', g.corp), d => decision(g, d))
    assert.equal(keep.zone, 'hand')
    assert.equal(long.filter(t => t.zone !== 'hand').length, 2 - waiting)
    g.active = 'runner'
    run(g, undefined, 'archives')
    window(g, 'approach-server')
    assert.equal(long.filter(t => t.zone === 'deck').length, 2 - waiting)
    assert.ok(!g.corp.discard.some(t => t.card.type === 'agenda'))
  }
})

test('Spin Doctor draws through an agenda flood while leaving room for the next mandatory draw', () => {
  for (const shallow of [false, true]) {
    const g = fixture()
    g.active = 'corp'
    const doctor = put(g, 'spin_doctor', 'new')
    for (let i = 0; i < 4; i++) add(g, 'send_a_message')
    if (shallow) g.corp.deck.length = 3
    window(g, 'response')
    assert.equal(doctor.rezzed, !shallow)
  }
})

test('Moon Pool hides only the agenda needed to prevent a winning HQ access', () => {
  for (const threatened of [false, true]) {
    const g = fixture()
    const pool = put(g, 'moon_pool', 'new')
    const spare = put(g, 'moon_pool', 'new')
    if (threatened) g.addToScore(add(g, 'send_a_message'), 'runner')
    g.check()
    const prize = add(g, 'send_a_message')
    const next = add(g, 'false_lead')
    run(g, undefined, 'hq')
    window(g, 'approach-server')
    assert.equal(prize.zone, threatened ? 'deck' : 'hand')
    assert.equal(next.zone, 'hand')
    assert.equal([pool, spare].filter(p => p.zone === 'installed' && !p.rezzed).length, threatened ? 1 : 2)
  }
})

test('Moon Pool counts extra HQ accesses and leaves enough room to recover a facedown agenda', () => {
  const g = fixture()
  put(g, 'moon_pool', 'new')
  put(g, 'docklands_pass')
  g.addToScore(add(g, 'send_a_message'), 'runner')
  g.check()
  const waiting = add(g, 'offworld_office', 'discard')
  const prize = add(g, 'offworld_office')
  const next = add(g, 'false_lead')
  run(g, undefined, 'hq')
  window(g, 'approach-server')
  assert.equal(waiting.zone, 'deck')
  assert.equal(prize.zone, 'deck')
  assert.equal(next.zone, 'hand')
})
