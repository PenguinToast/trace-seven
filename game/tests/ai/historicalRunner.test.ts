import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { type Memory } from '../../ai/memory.ts'
import { rank } from '../../ai/policy.ts'
import { bestRun, run } from '../../ai/runner/runs.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

function turn(g: ReturnType<typeof fixture>, m: Memory = {}) {
  g['current'] = { side: 'runner', phase: 'action', options: [...g['clickActions']('runner')] }
  return context(g.project('runner'), 'hard', m, { hedge_fund: 8, ice_wall: 2 })
}

test('Medium takes enough accesses to reach an agenda under a retained R&D card', () => {
  const g = fixture()
  put(g, 'medium')
  const agenda = add(g, 'hostile_takeover', 'deck')
  g.corp.deck.splice(g.corp.deck.indexOf(agenda), 1)
  g.corp.deck.splice(1, 0, agenda)
  const m: Memory = {}
  const pilot = hardPilot(g, 'runner', { hedge_fund: 8, hostile_takeover: 1 }, m)
  play(g.makeRun('rd'), pilot)
  assert.ok(!g.runner.scored.includes(agenda))
  const x = turn(g, m)
  assert.ok(run(x, x.server('rd')!).score > 4)
  play(g.makeRun('rd'), pilot)
  assert.ok(g.runner.scored.includes(agenda))
})

test('Special Order finds a breaker for the locked central instead of duplicating a class in grip', () => {
  const g = fixture()
  rez(g, 'ice_wall', 'rd')
  add(g, 'mimic')
  add(g, 'mimic', 'deck')
  const answer = add(g, 'corroder', 'deck')
  play(g.play(add(g, 'special_order')), hardPilot(g, 'runner', { ice_wall: 3 }))
  assert.ok(g.runner.hand.includes(answer))
})

test('Siphon uses the large payout but keeps the breach if the tags would enable a lethal response', () => {
  function siphon(clicks: number) {
    const g = fixture()
    g.runner.clicks = clicks
    g.corp.credits = 12
    add(g, 'hedge_fund')
    play(g.play(add(g, 'account_siphon')), hardPilot(g, 'runner', { scorched_earth: 2 }))
    return [g.corp.credits, g.runner.tags]
  }
  assert.deepEqual(siphon(4), [7, 2])
  assert.deepEqual(siphon(0), [12, 0])
})

test('Temüjin picks an open central and remembers its payout for another trip to the same R&D card', () => {
  const g = fixture()
  rez(g, 'ice_wall')
  const m: Memory = {}
  const pilot = hardPilot(g, 'runner', { ice_wall: 1, hedge_fund: 8 }, m)
  const contract = put(g, 'temujin_contract', undefined, pilot)
  assert.equal(m.marks?.[contract.uid], 'rd')
  g.runner.credits = 0
  play(g.makeRun('rd'), pilot)
  assert.equal(g.runner.credits, 4)
  const x = turn(g, m)
  assert.ok(run(x, x.server('rd')!).score > 4)
})

test('Inside Job opens a single layer without assigning bypass to Guard', () => {
  const route = (ice: string) => {
    const g = fixture()
    rez(g, ice, 'rd')
    add(g, 'inside_job')
    const x = turn(g)
    return bestRun(x, 'inside_job', ['rd']).score
  }
  assert.ok(route('ice_wall') > 0)
  assert.ok(route('guard') < 0)
})

test('A protected Data Leak Reversal spends its clicks emptying R&D', () => {
  const g = fixture()
  g.flags['success:hq'] = 1
  put(g, 'paparazzi')
  put(g, 'data_leak_reversal')
  g.corp.deck.splice(3)
  assert.equal(rank(turn(g))?.action.id, 'data_leak_reversal')
})

test('Spend Turning Wheel on the attacked pile to reach the agenda under the first card', () => {
  const g = fixture()
  put(g, 'the_turning_wheel').counters.power = 2
  const agenda = add(g, 'hostile_takeover', 'deck')
  g.corp.deck.splice(g.corp.deck.indexOf(agenda), 1)
  g.corp.deck.splice(1, 0, agenda)
  play(g.makeRun('rd'), hardPilot(g, 'runner', { hedge_fund: 8, hostile_takeover: 1 }))
  assert.ok(g.runner.scored.includes(agenda))
})

test('Keep the grip for cybernetic install damage unless the rig already prevents it', () => {
  const g = fixture()
  add(g, 'net_ready_eyes')
  add(g, 'corroder')
  g.runner.clicks = 1
  assert.notEqual(rank(turn(g))?.action.id, 'net_ready_eyes')
  put(g, 'chrome_parlor')
  assert.equal(rank(turn(g))?.action.id, 'net_ready_eyes')
})

test('Escher trades the expensive R&D stop for the barrier it can break and ends the swap picker', () => {
  const g = fixture()
  put(g, 'corroder')
  const hard = rez(g, 'tollbooth', 'rd')
  const easy = rez(g, 'ice_wall', 'archives')
  const pilot = hardPilot(g, 'runner', { ice_wall: 1, tollbooth: 1 })
  let decisions = 0
  play(g.play(add(g, 'escher')), d => {
    assert.ok(++decisions < 20)
    return pilot(d)
  })
  assert.equal(hard.server, 'archives')
  assert.equal(easy.server, 'rd')
})

test('Mandatory Seed Replacement reinforces R&D, then leaves the better layout intact', () => {
  const g = fixture()
  g.active = 'corp'
  put(g, 'corroder')
  const hard = rez(g, 'tollbooth', 'archives')
  const easy = rez(g, 'ice_wall', 'rd')
  const pilot = hardPilot(g, 'corp', { corroder: 1 })
  let decisions = 0
  const agenda = put(g, 'mandatory_seed_replacement', 'new')
  agenda.counters.advancement = 6
  play(g.score(agenda), d => {
    assert.ok(++decisions < 20)
    return pilot(d)
  })
  assert.equal(hard.server, 'rd')
  assert.equal(easy.server, 'archives')
})
