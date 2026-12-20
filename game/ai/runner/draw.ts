import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Context } from '../context.ts'
import { remainingDeck } from '../remaining.ts'
import { plan, type Plan } from '../shared.ts'
import { cashEvents, runnerTraits } from '../traits.ts'
import { coreCost } from './core.ts'
import { centralRisk, clicksToClear } from './targets.ts'

const gripAgendas = Object.keys(cardHints).filter(id => cardHints[id]?.advancement === 'grip')

// A sequence of basic draws gets the first-draw bonus only once.
export function basicCards(x: Context, clicks: number) {
  if (!clicks) return 0
  let n = clicks
  if (x.opponent?.list) for (const f of x.v.rig)
    if (!f.suppressed && !f.facedown && !f.turnLimits?.[0]?.used) n += cardHints[f.id!]?.extraBasicDraw ?? 0
  return Math.min(x.v.runner.deck, n)
}

// Count a guaranteed single-credit reward only for the first
// basic draw. Extra genetic triggers are not part of the estimate.
export function basicIncome(x: Context) {
  if (!x.opponent?.list || x.m.collectedDraw) return 0
  return Number(x.v.rig.some(f => !f.facedown && !f.suppressed && runnerTraits.basicDrawReward.has(f.id!)))
}

// Spending a click to fill the last slot can forfeit a free draw.
export function freeRefill(x: Context) {
  const { runner: r, rig } = x.v
  if (r.hand.length < r.handSize - 1 || !r.deck) return false
  return rig.some(t => !t.facedown && !t.suppressed && cardHints[t.id!]?.endDrawBelowLimit) &&
    !rig.some(t => !t.facedown && !t.suppressed && runnerTraits.basicDrawReward.has(t.id!))
}

export function drawForPressure(x: Context): Plan | undefined {
  const { runner: r, actions } = x.v
  const hand = r.hand.length
  if (!x.opponent?.list || !r.deck || hand >= r.handSize) return
  const { possible } = x.opponent

  // Installing from HQ leaves two clicks for advancing or raising money.
  // Three cards in grip close that window without guessing what is in HQ.
  if (hand + Math.max(0, hand - x.v.corp.credits) <= 2 && r.clicks <= 3 - hand &&
      gripAgendas.some(id => possible(id)))
    return plan(hand < 2 ? 10.1 : 6.7, 'Raise the cost of scoring an agenda from HQ.')

  // A run event leaves the grip before access. Use the same damage and
  // on-success draw estimates as the run planner, including winning steals.
  const rd = x.server('rd')
  if (rd && (centralRisk(x, rd, hand, '') || actions.some(a => {
    if (a.kind !== 'play' || a.secondary) return false
    const id = a.id ?? x.face(a.card)?.id
    return id && cards[id].subtypes.includes('run') && centralRisk(x, rd, hand - 1 - coreCost(id), id)
  })))
    return plan(hand < 2 ? 10.1 : 6.6, 'Draw enough cards to survive a breach.')

  // If a basic credit cannot finish clearing tags, a pressure deck may
  // get more value from drawing a run or an economy event. Count only
  // the copies left in the stack, including after discards and installs.
  if (hand <= 3 && r.tags && r.credits < 2 && clicksToClear(r.tags, r.credits) > r.clicks) {
    const pool = remainingDeck(x.v)
    if (!pool) return
    let outs = 0
    for (const id in pool)
      if (cashEvents.has(id) || cards[id].subtypes.includes('run')) outs += pool[id]
    if (outs / r.deck >= 0.25) return plan(6.7, 'Look for a run or income before rebuilding credits.')
  }
}
