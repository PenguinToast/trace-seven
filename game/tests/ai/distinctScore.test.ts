import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { scoreDiscovery } from '../../ai/corp/scoreDiscovery.ts'
import { observeDecision } from '../../ai/memory.ts'
import { add, fixture, next, play, put } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

test('After the first draw, combine a restricted action with an unrestricted click operation to win', () => {
  for (const [agenda, clicks] of [['project_ingatan', 'nanomanagement'], ['project_atlas', 'biotic_labor']]) {
    const g = fixture('mirrormorph_endless_iteration')
    g.active = 'corp'
    add(g, agenda)
    for (let i = 0; i < 3; i++) add(g, 'ice_wall')
    add(g, clicks, 'deck')
    g['lists'].corp = { [agenda]: 1, [clicks]: 2, hedge_fund: 8, ice_wall: 3 }
    const card = add(g, clicks, 'deck')
    g.corp.deck.splice(g.corp.deck.indexOf(card), 1)
    g.corp.deck.unshift(card)
    put(g, 'corroder')
    g.corp.credits = 7
    g.corp.clicks = 3
    g.corp.extraPoints = g.goal - 2
    g.check()
    const memory: Memory = {}
    const list = { sure_gamble: 8, corroder: 1 }
    let draw = true
    assert.throws(() => play(g.actionPhase('corp', g.corp), d => {
      if (d.side !== 'corp') return next(d)
      const v = decisionView(g, d)
      const pick = decide(v, 'hard', memory, list)
      if (draw && v.phase === 'action') {
        draw = false
        assert.equal(pick.action.kind, 'draw')
        assert.ok(Math.abs(pick.dig!.probability - 0.2) < 1e-9)
      }
      return v.actions.indexOf(pick.action)
    }), () => g.winner === 'corp')
    assert.equal(g.corp.scored[0].id, agenda)
    assert.equal(g.corp.credits, 0)
  }
})

test('The identity cannot fund a repeated fourth advance or reward repeated operations', () => {
  const g = fixture('mirrormorph_endless_iteration')
  g.active = 'corp'
  const agenda = put(g, 'project_atlas', 'new')
  add(g, 'biotic_labor')
  g.corp.clicks = 1
  g.corp.credits = 7
  function score(taken: string[], suppressed = false) {
    const v = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
    if (suppressed) v.corp.identity.suppressed = { source: 'employee_strike', until: 'corpTurn' }
    const m: Memory = { turn: v.turn, mirrorActions: taken }
    const x = observeDecision(v, 'hard', m, { sure_gamble: 3 })
    return scoreDiscovery(x, { action: v.actions.find(a => a.kind === 'draw')!, score: 0, reason: '' }, true)
  }
  assert.equal(score(['install', 'draw']).distinctMode, 'action')
  assert.equal(score(['install', 'advance']).sequence, undefined)
  assert.equal(score(['install', 'operation']).sequence, undefined)
  assert.equal(score(['install', 'draw'], true).sequence, undefined)
  // The click operation supplies both remaining advances. Take the
  // identity's credit when neither credit nor advance can come fourth.
  agenda.counters.advancement = 1
  g.corp.credits = 5
  assert.equal(score(['advance', 'credit']).distinctMode, 'gain')
})
