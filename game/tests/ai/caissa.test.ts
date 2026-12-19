import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import { add, fixture, next, play, put, rez, type Answer } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function board() {
  const g = fixture()
  const pilot: Answer = d => {
    if (d.side === 'corp') return next(d)
    const v = decisionView(g, d)
    v.decklist = { deep_red: 2, knight: 2, bishop: 2, pawn: 2, rook: 2 }
    return v.actions.indexOf(decide(v, 'hard', {}, {}).action)
  }
  put(g, 'deep_red')
  return { g, pilot }
}

test('Deep Red puts Bishop on the code gate that Yog needs weakened and Rook on a row of unrezzed ice', () => {
  const { g, pilot } = board()
  put(g, 'yog_0')
  const gate = rez(g, 'tollbooth', 'rd')
  const hq = put(g, 'ice_wall', 'hq')
  put(g, 'ice_wall', 'hq')
  const bishop = add(g, 'bishop')
  const rook = add(g, 'rook')
  play(g.install(bishop), pilot)
  play(g.install(rook), pilot)
  assert.equal(bishop.host, gate)
  assert.equal(g.strength(gate), 3)
  assert.equal(rook.host?.server, hq.server)
})

test('Pawn takes a single-ice central and promotes a useful Knight from the heap', () => {
  const { g, pilot } = board()
  put(g, 'ice_wall', 'rd')
  put(g, 'ice_wall', 'rd')
  const host = rez(g, 'wall_of_static', 'hq')
  const pawn = add(g, 'pawn')
  const knight = add(g, 'knight', 'discard')
  add(g, 'rook')
  play(g.install(pawn), pilot)
  assert.equal(pawn.host, host)
  play(g.makeRun('archives'), pilot)
  assert.equal(pawn.zone, 'discard')
  assert.equal(knight.host, host)
})

test('Knight moves to a scoring remote after a fracter takes over its old route', () => {
  const { g, pilot } = board()
  const wall = rez(g, 'ice_wall', 'rd')
  const knight = add(g, 'knight')
  play(g.install(knight), pilot)
  assert.equal(knight.host, wall)
  put(g, 'corroder')
  const code = rez(g, 'enigma', 'new')
  const prize = put(g, 'project_beale', code.server)
  prize.counters.advancement = 2
  for (const id of ['deep_red', 'corroder', 'corroder', 'pawn']) add(g, id)
  g.runner.clicks = 2
  play(g['actionPhase']('runner', g.runner), pilot)
  assert.equal(knight.host, code)
  assert.ok(g.runner.scored.includes(prize))
})
