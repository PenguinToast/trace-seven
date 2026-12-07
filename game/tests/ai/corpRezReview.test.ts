import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { add, fixture, play, put } from '../rulings/rigCases.ts'

function defend(answer: string, bank = 3, discarded = false) {
  const m = fixture()
  const inner = put(m, 'afshar', 'new')
  const outer = put(m, 'palisade', inner.server)
  put(m, 'off_the_books', inner.server)
  put(m, 'gauss')
  put(m, 'self_modifying_code')
  const breaker = add(m, answer, 'deck')
  if (discarded) m.move(breaker, 'discard')
  m.runner.credits = 8
  m.corp.credits = bank
  const memory: Memory = {}, runner: Memory = {}
  play(m.makeRun(inner.server!), d => {
    const saved = m['current']
    m['current'] = d
    const v = m.project(d.side)
    m['current'] = saved
    const key = d.side === 'runner' ? choose(v, 'hard', runner)
      : choose(v, 'hard', memory, { self_modifying_code: 1, gauss: 1, [answer]: 1, sure_gamble: 8 })
    return v.actions.findIndex(a => a.key === key)
  })
  return [outer.rezzed, inner.rezzed]
}

test('Hard saves the last three credits for the unbreakable inner ice guarding an agenda', () => {
  assert.deepEqual(defend('cleaver'), [false, true])
  assert.deepEqual(defend('cleaver', 6), [true, true])
})

test('A listed, searchable decoder makes the inner stop unreliable', () => {
  assert.deepEqual(defend('unity'), [true, false])
  assert.deepEqual(defend('unity', 3, true), [false, true])
})
