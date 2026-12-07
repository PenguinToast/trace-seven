import test from 'node:test'
import assert from 'node:assert/strict'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { tagDamage } from '../../ai/runner/targets.ts'
import { add, fixture, put } from '../rulings/rigCases.ts'

test('Paying for one of three tags should not strand the event that funds removal', () => {
  const g = fixture()
  g.runner.tags = g.runner.clicks = 3
  g.runner.credits = 2
  add(g, 'strike_fund')
  add(g, 'carmen')
  add(g, 'mutual_favor')
  put(g, 'telework_contract')
  g['current'] = { side: 'runner', phase: 'action', options: [...g['basics']('runner')] }
  const x = context(g.project('runner'), 'hard', {}, { predictive_planogram: 2 })
  assert.equal(rank(x)!.action.id, 'strike_fund')
})

test('Hard protects an exposed resource but can stay tagged safely with no live punishment', () => {
  const g = fixture()
  g.runner.tags = g.runner.clicks = 1
  g.runner.credits = 2
  function choice(list: Record<string, number>) {
    g['current'] = { side: 'runner', phase: 'action', options: [...g['basics']('runner')] }
    return rank(context(g.project('runner'), 'hard', {}, list))!.action.kind
  }
  assert.notEqual(choice({ hedge_fund: 3 }), 'remove-tag')
  assert.equal(choice({ end_of_the_line: 1 }), 'remove-tag')
  const run = add(g, 'eye_for_an_eye')
  assert.equal(choice({ hedge_fund: 3 }), 'remove-tag')
  g.move(run, 'discard')
  assert.notEqual(choice({ hedge_fund: 3 }), 'remove-tag')
  put(g, 'red_team')
  assert.equal(choice({ hedge_fund: 3 }), 'remove-tag')
})

test('A tag matters for a scorable agenda, even after the Runner saw its only copy installed', () => {
  const g = fixture()
  const agenda = put(g, 'orbital_superiority', 'new')
  const list = { orbital_superiority: 1 }
  const risk = (remembered = false) => tagDamage(context(g.project('runner'), 'hard',
    remembered ? { knownRoots: { [agenda.uid]: agenda.id } } : {}, list), 1)
  assert.equal(risk(), 0)
  agenda.counters.advancement = 1
  g.corp.credits = 2
  assert.equal(risk(), 0)
  g.corp.credits = 3
  assert.equal(risk(), 4)
  assert.equal(risk(true), 4)
  g.move(agenda, 'discard')
  agenda.faceup = true
  assert.equal(risk(), 0)
})
