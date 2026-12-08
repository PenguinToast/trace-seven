import test from 'node:test'
import assert from 'node:assert/strict'
import { choose } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { run } from '../../ai/runner/runs.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

test('Hard tutors for the opposing ice mix but takes a breaker for a known stop first', () => {
  function fetch(list: Record<string, number>, exposed = false) {
    const g = fixture()
    if (exposed) rez(g, 'palisade', 'rd')
    add(g, 'cleaver', 'deck')
    add(g, 'unity', 'deck')
    add(g, 'mutual_favor')
    const event = g['basics']('runner').find(a => a.id === 'mutual_favor')!
    play(event.exec!(), d => {
      if (d.side !== 'runner') return next(d)
      const v = decisionView(g, d)
      const key = choose(v, 'hard', {}, list)
      return v.actions.findIndex(a => a.key === key)
    })
    return g.runner.hand.map(f => f.id)
  }
  assert.deepEqual(fetch({ palisade: 3, whitespace: 1 }), ['cleaver'])
  assert.deepEqual(fetch({ palisade: 1, whitespace: 3 }), ['unity'])
  assert.deepEqual(fetch({ palisade: 1, whitespace: 3 }, true), ['cleaver'])
})

test('Hard weighs the remaining affordable ice, without knowing which card is installed', () => {
  const g = fixture()
  put(g, 'cleaver')
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  const ice = put(g, 'palisade', 'rd')
  g.corp.credits = 3
  function value(list: Record<string, number>) {
    const v = g.project('runner')
    const x = context(v, 'hard', {}, list)
    assert.equal(x.face(ice.uid)?.id, undefined)
    return run(x, x.server('rd')!).score
  }
  const allCovered = value({ palisade: 2 })
  const mix = value({ palisade: 1, whitespace: 1 })
  assert.ok(mix < allCovered)
  assert.ok(value({ palisade: 1, whitespace: 3 }) < mix)
  assert.equal(value({ palisade: 1, karuna: 1 }), allCovered)
  g.corp.credits = 4
  assert.ok(value({ palisade: 1, karuna: 1 }) < allCovered)
  add(g, 'karuna', 'discard').faceup = true
  assert.equal(value({ palisade: 1, karuna: 1 }), allCovered)
})
