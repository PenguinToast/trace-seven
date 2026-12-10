import test from 'node:test'
import assert from 'node:assert/strict'
import { context } from '../../ai/context.ts'
import { run } from '../../ai/runner/runs.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

test('A run started by Debbie can spend her last credit to finish a Leech-assisted break', () => {
  const g = fixture()
  rez(g, 'maskirovka')
  const prize = add(g, 'offworld_office')
  put(g, 'curupira')
  const leech = put(g, 'leech')
  leech.counters.virus = 3
  const debbie = put(g, 'debbie_downtown_moreira')
  debbie.counters.credit = 1
  g.runner.credits = 1
  const choose = hardPilot(g, 'runner', { maskirovka: 3, offworld_office: 3 })
  play(g.makeRun('hq'), choose)
  assert.equal(leech.counters.virus, 3)
  assert.equal(debbie.counters.credit, 1)
  assert.equal(g.runner.credits, 1)
  play(g.makeRun('hq', debbie), choose)
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(debbie.counters.credit ?? 0, 0)
  assert.equal(g.runner.credits, 0)
})

test('Price the drain before the break, but preserve hosted credits and ignore spent advancements', () => {
  const g = fixture()
  const prize = put(g, 'offworld_office', 'new')
  prize.faceup = true
  const ice = rez(g, 'mestnichestvo', prize.server)
  put(g, 'unity')
  function reachable(via = '') {
    const x = context(g.project('runner'), 'hard', {}, { mestnichestvo: 3, offworld_office: 3 })
    return run(x, x.server(prize.server!)!, via).prize === 2
  }
  ice.counters.advancement = 1
  g.runner.credits = 5
  assert.equal(reachable(), false)
  g.runner.credits = 8
  assert.equal(reachable(), true)
  g.runner.credits = 1
  assert.equal(reachable('overclock'), true)
  g.runner.credits = 5
  ice.counters.advancement = 0
  assert.equal(reachable(), true)
})

test('Gain the missing credit before taking a blind access with a global steal fee', () => {
  const g = fixture()
  const fee = rez(g, 'magistrate_revontulet', 'new')
  rez(g, 'maskirovka', fee.server)
  rez(g, 'maskirovka', 'rd')
  const prize = add(g, 'next_big_thing')
  g.runner.credits = 2
  g.runner.clicks = 2
  g.runner.extraPoints = g.goal - 3
  for (let i = 0; i < 5; i++) add(g, 'unity')
  g.check()
  const choose = hardPilot(g, 'runner', { next_big_thing: 3, magistrate_revontulet: 3, maskirovka: 3 })
  const act = () => {
    const options = g['basics']('runner')
    return options[choose({ side: 'runner', phase: 'action', options })]
  }
  assert.equal(act().kind, 'credit')
  g.runner.credits++
  g.runner.clicks--
  assert.equal(act().server, 'hq')
  assert.throws(() => play(g.makeRun('hq'), choose), () => g.winner === 'runner')
  assert.ok(g.runner.scored.includes(prize))
})

test('Buy extra HQ accesses only if the steal fee still fits, including run credits', () => {
  for (const extra of [0, 1]) {
    const g = fixture()
    rez(g, 'magistrate_revontulet', 'new')
    const cup = put(g, 'cupellation')
    g.host(cup, add(g, 'hedge_fund'))
    put(g, 'cezve').counters.credit = extra
    for (let i = 0; i < 3; i++) add(g, 'next_big_thing')
    g.runner.credits = 3
    const choose = hardPilot(g, 'runner', { next_big_thing: 3, magistrate_revontulet: 3 })
    play(g.makeRun('hq'), choose)
    assert.equal(cup.zone, extra ? 'discard' : 'installed')
    assert.equal(g.runner.scored.length, 1)
  }
})
