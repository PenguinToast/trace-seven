import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, decide } from '../../ai.ts'
import { Match } from '../../engine.ts'
import { library } from '../../lists.ts'
import { add, install, start } from '../rulings/corpRulingsHelpers.ts'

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
  // Take the missing credit as a basic action or as the identity reward.
  // Either route must pay for all three advances before the Runner acts.
  assert.ok(decisions.some(a => a.kind === 'credit' || a.mode === 'gain'))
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

test('Hard chains paid clicks and the distinct advance to score an exposed agenda from HQ', () => {
  for (const [bass, credits, target, scores] of [
    [true, 12, 'melies_city_luxury_line', true],
    [true, 11, 'melies_city_luxury_line', false],
    [false, 11, 'architect_deployment_test', true],
    [false, 13, 'melies_city_luxury_line', false],
  ] as const) {
    const r = library['adv-criminal']
    const g = new Match('extended shift', library['adv-hb'], r)
    for (const f of g.corp.hand.slice()) g.move(f, 'deck')
    if (bass) install(g, 'bass_ch1r180g4', 'new')
    else add(g, 'nanomanagement')
    const prize = add(g, target)
    add(g, 'nanomanagement', 'deck')
    g.corp.credits = credits
    start(g)
    const memory = {}
    for (let i = 0; g.active === 'corp' && g.actingSeat === 'corp' && i < 30; i++) {
      const { action } = decide(g.project('corp'), 2, memory, r.cards, true)
      if (!scores && action.card === prize.uid) assert.notEqual(action.kind, 'play')
      g.apply('corp', action.key)
      if (g.corp.scored.includes(prize)) break
    }
    assert.equal(g.corp.scored.includes(prize), scores, g.project('corp').log.slice(-8).join('\n'))
  }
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
