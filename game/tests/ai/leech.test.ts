import test from 'node:test'
import assert from 'node:assert/strict'
import { choose, type Memory } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { serverDefense } from '../../ai/corp/defense.ts'
import { price } from '../../ai/encounters.ts'
import type { Decision } from '../../engine/api.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'

function runner(g: ReturnType<typeof fixture>) {
  const memory: Memory = {}
  return (d: Decision) => {
    if (d.side === 'corp') return next(d)
    const prev = g['current']
    g['current'] = d
    const v = g.project('runner')
    g['current'] = prev
    const key = choose(v, 'hard', memory)
    return v.actions.findIndex(a => a.key === key)
  }
}

test('A charged Leech cuts the cost of passing N-Pot at threat four from five to two', () => {
  const g = fixture()
  for (let i = 0; i < 2; i++) play(g.agenda(put(g, 'offworld_office', 'new'), 'corp'))
  rez(g, 'n_pot', 'hq')
  put(g, 'buzzsaw')
  const leech = put(g, 'leech')
  leech.counters.virus = 1
  const prize = add(g, 'offworld_office')
  const x = context(g.project('corp'), 'hard', {})
  const hq = x.server('hq')!
  assert.equal(price(x, hq.ice[0], hq), 5)
  assert.equal(serverDefense(x, hq, 0).tax, 2)
  assert.equal(serverDefense(context(x.v, 'medium', {}), hq, 0).tax, 5)
  g.runner.credits = 2
  play(g.makeRun('hq'), runner(g))
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.credits, 0)
  // The successful central run replaces the counter spent on the way in.
  assert.equal(leech.counters.virus, 1)
})

test('The Corp and Runner budget each Leech counter only once across two layers', () => {
  const g = fixture()
  put(g, 'buzzsaw')
  put(g, 'leech').counters.virus = 1
  const prize = put(g, 'offworld_office', 'new')
  prize.faceup = true
  rez(g, 'sleipnir', prize.server)
  rez(g, 'sleipnir', prize.server)
  g.runner.clicks = 1
  g.runner.credits = 4
  function attack(tax: number) {
    const x = context(g.project('corp'), 'hard', {})
    assert.equal(serverDefense(x, x.server(prize.server)!, 0).tax, tax)
    const options = g['basics']('runner')
    return options[runner(g)({ side: 'runner', phase: 'action', options })]
  }
  assert.notEqual(attack(7).server, prize.server)
  put(g, 'leech').counters.virus = 1
  const run = attack(4)
  assert.equal(run.server, prize.server)
  play(run.exec!(), runner(g))
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.credits, 0)
})

test('Save Leech for Buzzsaw when weakening the outer sentry saves less or nothing', () => {
  for (const charges of [1, 2]) {
    const g = fixture()
    put(g, 'buzzsaw')
    put(g, 'carmen')
    const leech = put(g, 'leech')
    leech.counters.virus = charges
    const prize = put(g, 'offworld_office', 'new')
    rez(g, 'sleipnir', prize.server)
    rez(g, 'ballista', prize.server)
    // Carmen pumps by three for two credits. Buzzsaw pumps by one for three.
    const x = context(g.project('corp'), 'hard', {})
    assert.equal(serverDefense(x, x.server(prize.server)!, 0).tax, 5)
    g.runner.credits = 5
    play(g.makeRun(prize.server!), runner(g))
    assert.ok(g.runner.scored.includes(prize))
    assert.equal(g.runner.credits, 0)
    assert.equal(leech.counters.virus, charges - 1)
  }
})
