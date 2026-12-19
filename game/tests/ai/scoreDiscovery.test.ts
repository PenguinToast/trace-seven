import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { fixture, add, play, put, next } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function position(cash: number, ...hand: string[]) {
  const g = fixture('jinteki_replicating_perfection')
  g.active = 'corp'
  g.turn = 3
  g.corp.credits = cash
  g.goal = 7
  for (const id of hand) add(g, id)
  return g
}

function turn(g: ReturnType<typeof position>, memory: Memory = {}) {
  const lines: string[][] = []
  g.corp.clicks = 3
  play(g['actionPhase']('corp', g.corp), d => {
    if (d.side !== 'corp') return next(d)
    const v = decisionView(g, d)
    const pick = decide(v, 'hard', memory, { sure_gamble: 3 })
    if (pick.sequence) lines.push(pick.sequence)
    return v.actions.indexOf(pick.action)
  })
  return lines
}

test('Two different click sources and either eligible placement score five advances from HQ', () => {
  for (const tool of ['shipment_from_tennin', 'psychographics']) {
    const g = position(13, 'the_future_perfect', 'biotic_labor', 'nanomanagement', tool)
    if (tool === 'psychographics') g.runner.tags = 2
    const lines = turn(g)
    assert.ok(lines.some(line => ['biotic_labor', 'nanomanagement', tool].every(id => line.includes(id))))
    assert.equal(g.corp.scored[0]?.id, 'the_future_perfect')
    assert.equal(g.corp.credits, 0)
  }
})

test('An unavailable operation, missing cash, Clot or a missing click source prevents the fast score', () => {
  for (const block of ['lastRun', 'cash', 'clot', 'copy', 'timing']) {
    const g = position(block === 'cash' ? 12 : 13, 'the_future_perfect', 'biotic_labor',
      block === 'timing' ? 'seamless_launch' : 'shipment_from_tennin')
    if (block !== 'copy') add(g, 'nanomanagement')
    if (block === 'lastRun') g.flags.lastSuccess = 1
    if (block === 'clot') put(g, 'clot')
    assert.ok(!turn(g).some(line => line.includes('score the_future_perfect')), block)
    assert.equal(g.corp.scored.length, 0)
  }
})

test('Bank for a mixed fast score without exposing the agenda, then recheck the new turn', () => {
  const g = position(9, 'nisei_mk_ii', 'biotic_labor', 'nanomanagement')
  const memory: Memory = {}
  turn(g, memory)
  assert.ok(g.corp.hand.some(f => f.id === 'nisei_mk_ii'))
  assert.equal(g.corp.credits, 12)
  g.turn++
  g.serial += 2
  turn(g, memory)
  assert.equal(g.corp.scored[0]?.id, 'nisei_mk_ii')
})
