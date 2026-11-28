import assert from 'node:assert/strict'
import test from 'node:test'
import { choose } from '../../ai.ts'
import { Match } from '../../engine.ts'
import { library } from '../../lists.ts'
import { start } from '../rulings/corpRulingsHelpers.ts'

function firstTurn(credits: number, hand: string[], draws: string[]) {
  const g = new Match('fourth shift', library['adv-hb'], library['adv-criminal'])
  for (const f of g.corp.hand.slice()) g.move(f, 'deck')
  for (const id of hand) g.move(g.corp.deck.find(f => f.id === id)!, 'hand')
  for (const id of draws.slice().reverse()) g.move(g.corp.deck.find(f => f.id === id)!, 'deck')
  g.corp.credits = credits
  start(g)
  const memory = {}, decisions = []
  for (let i = 0; g.actingSeat === 'corp' && i < 20; i++) {
    const v = g.project('corp')
    const key = choose(v, 'hard', memory)
    decisions.push(v.actions.find(a => a.key === key)!)
    g.apply('corp', key)
  }
  assert.equal(g.active, 'runner')
  return { g, decisions }
}

test('Architect finds the full Mirrormorph fast score from HQ at six credits', () => {
  const { g, decisions } = firstTurn(6, ['project_ingatan'], ['nanomanagement'])
  assert.equal(decisions[0].kind, 'credit')
  assert.equal(decisions[3].mode, 'action')
  assert.equal(g.corp.scored[0].id, 'project_ingatan')
  assert.equal(g.corp.credits, 0)
  assert.equal(g.corp.points, 2)
})

test('Mirrormorph does not count two different operations as two distinct actions', () => {
  const { g, decisions } = firstTurn(5, ['project_ingatan', 'nanomanagement'], ['hedge_fund', 'bran_1_0'])
  assert.equal(decisions[0].id, 'hedge_fund')
  assert.ok(g.corp.hand.some(f => f.id === 'project_ingatan'))
  assert.ok(g.corp.hand.some(f => f.id === 'nanomanagement'))
})

test('Mirrormorph takes a useful fourth action or banks the guaranteed credit', () => {
  for (const card of ['hedge_fund', 'project_ingatan']) {
    const income = card === 'hedge_fund'
    const { g, decisions } = firstTurn(4, [], ['bran_1_0', card])
    assert.equal(decisions[3].mode, income ? 'action' : 'gain')
    assert.equal(g.corp.credits, income ? 9 : 6)
    assert.equal(g.installed('corp')[0].id, 'bran_1_0')
    assert.ok((income ? g.corp.discard : g.corp.hand).some(f => f.id === card))
  }
})
