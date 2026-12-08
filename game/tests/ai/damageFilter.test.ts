import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { Match } from '../../engine.ts'
import { library } from '../../lists.ts'
import { step } from '../rulings/corpRulingsHelpers.ts'

const damage = 'phat_gioan_baotixita'

function filter(matchPoint: boolean) {
  const corp = library.nrdb92328, runner = library['adv-anarch']
  const g = new Match('damage filter', corp, runner)
  for (const p of g.corp.hand.slice()) g.move(p, 'deck')
  function take(id: string) {
    const p = g.corp.deck.find(t => t.id === id)
    assert.ok(p, id)
    g.move(p, 'hand')
    return p
  }
  if (matchPoint) {
    g.addToScore(take('fujii_asset_retrieval'))
    g.addToScore(take('fujii_asset_retrieval'))
    take('false_lead')
    take('see_how_they_run')
  }
  // Both games see the same three cards and mandatory draw. Only the
  // second has a scoring target and two spare agendas for Moon Pool.
  for (const p of ['moon_pool', damage, 'fujii_asset_retrieval', 'hedge_fund'].map(take).reverse())
    g.move(p, 'deck')
  g.corp.identity.counters.power = 2
  g.corp.credits = 7
  step(g, 'keep')
  step(g, 'keep')
  const memory: Record<'corp' | 'runner', Memory> = { corp: {}, runner: {} }
  for (let i = 0; i < 40 && !g.winner && g.active === 'corp'; i++) {
    const v = g.project(g.actingSeat)
    g.apply(v.side, choose(v, 'hard', memory[v.side], v.side === 'corp' ? runner.cards : corp.cards))
    if (!matchPoint && g.corp.discard.length) break
  }
  return g
}

test('AU Co. keeps its first agenda damage asset over a speculative Moon Pool', () => {
  const g = filter(false)
  assert.equal(g.corp.discard[0]?.id, 'moon_pool')
  assert.ok(g.corp.hand.some(t => t.id === damage))
})

test('AU Co. keeps Moon Pool when recycling two agendas wins this turn', () => {
  const g = filter(true)
  assert.equal(g.corp.discard[0]?.id, damage)
  assert.ok(g.corp.scored.some(t => t.id === 'false_lead'))
  assert.equal(g.winner, 'corp')
})
