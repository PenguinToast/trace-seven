import assert from 'node:assert/strict'
import test from 'node:test'
import { observeDecision } from '../../ai/memory.ts'
import { context } from '../../ai/context.ts'
import { scoreWindow } from '../../ai/runner/scoreWindow.ts'
import { fixture, put } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function scenario(id: string, iced: boolean) {
  const g = fixture('haas_bioroid_engineering_the_future')
  const f = put(g, id, 'new')
  if (iced) put(g, 'ice_wall', f.server!)
  g.corp.credits = 3
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  const list = { project_vitruvius: 2, priority_requisition: 2, sansan_city_grid: 2, ice_wall: 1 }
  const x = context(v, 'hard', {}, list), s = x.server(f.server)!
  return { x, v, s, list, uid: f.uid }
}

test('A fresh protected install favors a score that can finish, but its title is still hidden', () => {
  const a = scenario('project_vitruvius', true), b = scenario('sansan_city_grid', true)
  const w = scoreWindow(a.x, a.s)
  assert.deepEqual(w, scoreWindow(b.x, b.s))
  assert.ok(w.ready > w.agenda * 0.5 && w.ready < w.agenda)
  const denied = scoreWindow(a.x, a.s, 1)
  assert.equal(denied.agenda, w.agenda)
  assert.equal(denied.ready, 0)
  const open = scenario('project_vitruvius', false)
  assert.equal(scoreWindow(open.x, open.s).agenda, open.x.agendaProbability(open.s))
})

test('A root is still credible after two turns when defense left the Corp unable to finish it', () => {
  const a = scenario('project_vitruvius', true)
  const read = (saved: number, credits: number) => {
    const memory = {}
    const observe = (turn: number, bank: number) => observeDecision(
      { ...a.v, turn, active: 'runner', corp: { ...a.v.corp, credits: bank } }, 'hard', memory, a.list)
    observe(1, 5)
    observe(1, saved)
    observe(2, 1)
    const x = observe(3, credits)
    return scoreWindow(x, x.server(a.s.id)!)
  }
  const broke = read(1, 3), passed = read(4, 3)
  assert.ok(broke.agenda > passed.agenda)
  assert.ok(broke.ready > passed.ready)
  assert.equal(read(1, 2).ready, 0)
})
