import { fixture, identity, add, pass } from './corpRulingsHelpers.ts'
import type { Decision } from '../../engine/api.ts'
export * from './corpRulingsHelpers.ts'
export function board(id = 'iain_stirling_retired_spook') {
  const g = fixture()
  g.serial = 7
  g.active = 'runner'
  g.runner.credits = g.corp.credits = 30
  g.runner.clicks = g.corp.clicks = 4
  g.runner.hand = []
  g.corp.hand = []
  g.corp.deck = []
  for (let i = 0; i < 10; i++) add(g, 'hedge_fund', 'deck')
  identity(g, id)
  return g
}
export function yes(d: Decision) {
  const i = d.options.findIndex(o => o.answer)
  return i < 0 ? pass(d) : i
}
