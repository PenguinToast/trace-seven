import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { serverDefense } from '../../ai/corp/defense.ts'
import { planBreak } from '../../ai/encounters.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'

function attack(g: ReturnType<typeof fixture>) {
  const memory: Memory = {}
  play(g.makeRun('rd'), d => {
    if (d.side === 'corp') return next(d)
    const previous = g['current']
    g['current'] = d
    const view = g.project('runner')
    g['current'] = previous
    const key = choose(view, 'hard', memory)
    return view.actions.findIndex(a => a.key === key)
  })
}

test('Use Leech to save a grip card, then finish Pharos with the already pumped Audrey', () => {
  const g = fixture()
  const prize = add(g, 'offworld_office', 'deck')
  rez(g, 'pharos', 'rd')
  const audrey = put(g, 'audrey_v2'), leech = put(g, 'leech')
  put(g, 'rising_tide')
  audrey.counters.virus = leech.counters.virus = 4
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  g.runner.credits = 5
  for (const side of ['runner', 'corp'] as const) {
    const x = context(g.project(side), 'hard', {})
    const s = x.server('rd')!
    const quote = planBreak(x, s.ice[0], s)
    assert.equal(quote.cost, 0)
    assert.equal(quote.grip, 1)
    assert.equal(quote.used[leech.uid], 2)
    assert.equal(quote.used[audrey.uid], 2)
  }
  attack(g)
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.credits, 5)
  assert.equal(g.runner.hand.length, 4)
  assert.equal(audrey.counters.virus, 2)
  assert.equal(leech.counters.virus, 3) // Two spent, one regained on success.
  assert.equal(g.runner.tags, 0)
})

test('Two layers cannot spend the same card or virus counter on separate Audrey encounters', () => {
  const g = fixture()
  rez(g, 'palisade', 'rd')
  rez(g, 'palisade', 'rd')
  const audrey = put(g, 'audrey_v2')
  add(g, 'sure_gamble')
  function blocked() {
    const x = context(g.project('runner'), 'hard', {})
    return serverDefense(x, x.server('rd')!, 0).stop
  }
  audrey.counters.virus = 2
  assert.equal(blocked(), true)
  add(g, 'sure_gamble')
  assert.equal(blocked(), false)
  audrey.counters.virus = 1
  assert.equal(blocked(), true)
})

test('an open deck list does not reveal the cost of an unrezzed inner layer to the Runner', () => {
  const g = fixture()
  put(g, 'palisade', 'rd')
  rez(g, 'pharos', 'rd')
  put(g, 'leech').counters.virus = 2
  put(g, 'cleaver')
  const x = context(g.project('runner'), 'hard', {}, { palisade: 1, pharos: 1 })
  const server = x.server('rd')!
  const [hidden, outer] = server.ice
  assert.equal(hidden.id, undefined)
  assert.equal(outer.id, 'pharos')
  const visible = { ...server, ice: [outer] }
  assert.deepEqual(planBreak(x, outer, server), planBreak(x, outer, visible))
})
