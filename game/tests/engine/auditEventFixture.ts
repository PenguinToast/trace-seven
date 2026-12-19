import { add, fixture, identity } from '../rulings/corpRulingsHelpers.ts'

export function runner() {
  const g = fixture()
  g.serial = 7
  g.active = 'runner'
  g.runner.hand = []
  g.runner.credits = 30
  g.runner.clicks = 4
  g.corp.credits = 30
  g.corp.hand = []
  g.corp.deck = []
  for (let i = 0; i < 10; i++) add(g, 'hedge_fund', 'deck')
  identity(g, 'iain_stirling_retired_spook')
  return g
}
