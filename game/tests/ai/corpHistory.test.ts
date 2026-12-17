import assert from 'node:assert/strict'
import test from 'node:test'
import { agendaRoom } from '../../ai/corp/scoring.ts'
import { observeDecision, type Memory } from '../../ai/memory.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'

test('After a theft, wait for the Runner to lose the money for the same room, unless R&D is short', () => {
  const g = fixture()
  g.active = 'corp'
  g.turn = 8
  g.corp.extraPoints = g.goal - 2
  g.check()
  g.corp.clicks = 3
  const site = rez(g, 'n_pot', 'new').server!
  rez(g, 'n_pot', site)
  const lost = put(g, 'superconducting_hub', site)
  play(g.agenda(lost, 'runner', true))
  const card = add(g, 'project_ingatan')
  const m: Memory = {}
  function score(observe = false, memory = m) {
    const v = g.project('corp')
    v.phase = 'action'
    if (!observe) delete v.events
    const x = observeDecision(v, 'hard', memory, {})
    return agendaRoom(x, x.server(site)!, x.face(card.uid)!).score
  }
  assert.ok(score(false, {}) > 0)
  assert.ok(score(true) < 0)
  assert.deepEqual(m.lostRooms, [site])
  g.turn++
  assert.ok(score() < 0)
  g.runner.credits = 1
  assert.ok(score() > 0)
  g.runner.credits = 30
  g.corp.deck.length = 4
  assert.ok(score() > 0)
})

test('A stalled HQ counts distinct turns and clears when the Corp scores or goes a turn without multiple agendas', () => {
  const g = fixture()
  g.active = 'corp'
  add(g, 'project_ingatan')
  add(g, 'offworld_office')
  const m: Memory = {}
  const count = () => observeDecision({ ...g.project('corp'), phase: 'action' }, 'hard', m, {}).m.hqFlood?.count
  assert.equal(count(), 1)
  assert.equal(count(), 1)
  g.turn++
  assert.equal(count(), 2)
  g.corp.extraPoints = 2
  g.check()
  assert.equal(count(), 1)
  g.corp.hand.pop()
  g.turn++
  count()
  g.turn++
  add(g, 'project_ingatan')
  assert.equal(count(), 1)
})
