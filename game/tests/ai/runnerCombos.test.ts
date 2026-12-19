import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { add, fixture, next, play, put, type Answer } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function board(decklist: Record<string, number>) {
  const g = fixture(), memory: Memory = {}
  const pilot: Answer = d => {
    if (d.side === 'corp') return next(d)
    const v = decisionView(g, d)
    v.decklist = decklist
    return v.actions.indexOf(decide(v, 'hard', memory, { ice_wall: 3 }).action)
  }
  return { g, pilot, memory }
}

test('DDoS makes an exactly funded Apocalypse possible through three unrezzed centrals', () => {
  const { g, pilot, memory } = board({ apocalypse: 3, ddos: 3 })
  for (const s of ['hq', 'rd', 'archives']) put(g, 'ice_wall', s)
  const denial = put(g, 'ddos')
  const event = add(g, 'apocalypse')
  add(g, 'sure_gamble')
  g.runner.credits = 3
  play(g['actionPhase']('runner', g.runner), pilot)
  assert.ok(memory.blockOuter)
  assert.equal(denial.zone, 'discard')
  assert.equal(event.zone, 'discard')
  assert.equal(g.corp.discard.length, 3)
})

test('Hyperdriver fits alongside two breakers when hosted by Leprechaun', () => {
  const { g, pilot } = board({ hyperdriver: 3, leprechaun: 2 })
  put(g, 'mimic')
  put(g, 'corroder')
  const host = put(g, 'leprechaun')
  const burst = add(g, 'hyperdriver')
  g.runner.clicks = 1
  play(g['actionPhase']('runner', g.runner), pilot)
  assert.equal(burst.host, host)
  assert.equal(g.memory(), 3)
  g.runner.clicks = 4
  play(g.emit('turnStart'), pilot)
  assert.equal(g.runner.clicks, 7)
  assert.ok(burst.marks.removed)
})

test('Eater can complete an Apocalypse turn without accessing cards', () => {
  const { g, pilot } = board({ apocalypse: 3, eater: 2 })
  for (const s of ['hq', 'rd', 'archives']) {
    const wall = put(g, 'ice_wall', s)
    play(g.rez(wall))
  }
  const eater = put(g, 'eater')
  const event = add(g, 'apocalypse')
  add(g, 'sure_gamble')
  play(g['actionPhase']('runner', g.runner), pilot)
  assert.equal(event.zone, 'discard')
  assert.equal(g.corp.discard.length, 3)
  assert.equal(eater.faceup, false)
})

test('A sweep deck puts an installable breaker in the heap instead of losing its last Apocalypse', () => {
  const { g, pilot } = board({ apocalypse: 3, paperclip: 2 })
  const payoff = add(g, 'apocalypse')
  const answer = add(g, 'paperclip')
  for (const id of ['sure_gamble', 'legwork', 'ddos', 'dirty_laundry']) add(g, id)
  play(g['discardPhase']('runner'), pilot)
  assert.equal(answer.zone, 'discard')
  assert.ok(g.runner.hand.includes(payoff))
})
