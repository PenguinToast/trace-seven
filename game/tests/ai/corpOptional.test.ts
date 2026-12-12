import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, recommend } from '../../ai.ts'
import type { Decision } from '../../engine/api.ts'
import { registry } from '../../registry.ts'
import { exercise, fixture, install, live, run, scored } from '../rulings/corpRulingsHelpers.ts'
import { decisionView } from './pilot.ts'

function pilot(g: ReturnType<typeof fixture>, list: Record<string, number> = { sure_gamble: 3 }) {
  return (d: Decision) => {
    if (d.side !== 'corp') return 0
    const v = decisionView(g, d)
    const key = choose(v, 'hard', {}, list)
    return v.actions.findIndex(a => a.key === key)
  }
}

test('Skirmish keeps its rezzed Descent instead of paying to rebuild the same defense', () => {
  for (const tier of [0, 1, 2]) {
    const g = fixture()
    const ice = live(g, 'descent', 'rd')
    g.active = 'corp'
    exercise(g.emit('turnStart'), d => {
      const v = decisionView(g, d)
      const key = choose(v, tier, {})
      return v.actions.findIndex(a => a.key === key)
    })
    assert.ok(ice.rezzed && ice.server === 'rd')
  }
})

test('Lightning Laboratory saves every counter on an empty or fully rezzed server', () => {
  const g = fixture()
  const ice = live(g, 'palisade', 'rd')
  g.active = 'runner'
  for (const server of ['hq', 'rd']) {
    scored(g, 'lightning_laboratory', 1)
    run(g).server = server
    exercise(g.emit('runStart'), d => {
      const hint = recommend(decisionView(g, d))!.action
      assert.equal(hint.mode ?? hint.answer, server === 'rd' ? 'skip-window' : false)
      return pilot(g)(d)
    })
    assert.ok(g.corp.scored.every(p => p.counters.agenda === 1))
    exercise(g.emit('turnEnd'), pilot(g))
    assert.ok(ice.rezzed)
  }
})

test('Lightning Laboratory checks whether the Runner can fetch an answer to the active ice', () => {
  function defend(list: Record<string, number>) {
    const g = fixture()
    scored(g, 'lightning_laboratory', 1)
    live(g, 'palisade', 'rd')
    const second = install(g, 'afshar', 'rd')
    install(g, 'self_modifying_code')
    g.corp.credits = 0
    g.runner.credits = 10
    g.active = 'runner'
    run(g)
    exercise(g.emit('runStart'), pilot(g, list))
    return second.rezzed
  }
  assert.equal(defend({ self_modifying_code: 1, sure_gamble: 3 }), false)
  assert.equal(defend({ self_modifying_code: 1, cleaver: 1 }), true)
})

test('Mestnichestvo drains the pool but saves its advancement against only temporary credits', () => {
  const g = fixture()
  const ice = live(g, 'mestnichestvo', 'rd')
  ice.counters.advancement = 1
  g.active = 'runner'
  run(g).credits = 4
  g.runner.credits = 0
  exercise(registry[ice.id].encounter!(g, ice), pilot(g))
  assert.equal(ice.counters.advancement, 1)
  g.runner.credits = 5
  exercise(registry[ice.id].encounter!(g, ice), pilot(g))
  assert.equal(ice.counters.advancement, 0)
  assert.equal(g.runner.credits, 2)
})
