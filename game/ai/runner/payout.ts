import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, type Pick, type Plan } from '../shared.ts'
import { engineCards, runnerTraits } from '../traits.ts'
import { basicCards, basicIncome } from './draw.ts'
import { availableDraws } from './grinder.ts'

export const persistent = Object.keys(cardHints).filter(id => {
  const h = cardHints[id]?.economyAction
  return cards[id]?.side === 'runner' && h?.repeat && h.credits >= 1 &&
    h.credits + (h.draw ?? 0) > h.clicks && !h.fromCounters && !h.trash && !h.drawPerPower
})
export const incomePrograms = persistent.filter(id => cards[id].type === 'program' &&
  cardHints[id]!.economyAction!.clicks === 1 && !cardHints[id]!.economyAction!.draw)

// Most actions have a fixed yield. Some convert part of their payout
// to draws, with the split changing after every activation.
export function projectedPayout(f?: Face) {
  const income = cardHints[f?.id ?? '']?.economyAction
  if (!income?.drawPerPower) return income
  const draw = counters(f, 'power')
  return { ...income, credits: income.credits - draw, draw }
}

// A prepared attack may depend on the exact grip size. Only add
// unsolicited draws when banking outside a planned line, and preserve
// the last grip's worth of cards for refills after damage.
export function efficientClick(x: Context, best: Pick, options: Pick[], banking = false) {
  const draw = best.action.kind === 'draw'
  if (!draw && best.action.kind !== 'credit') return best
  const { runner } = x.v
  const reward = basicIncome(x)
  if (draw && reward) return best
  const wanted = draw ? basicCards(x, 1) : 0
  let use = best, gain = draw ? 0 : 1
  for (const option of options) {
    const a = option.action
    if (a.kind !== 'ability' || (a.clickCost ?? 1) !== 1 || a.creditCost) continue
    const source = x.face(a.card)
    const h = projectedPayout(source)
    if (!source || source.hosted?.length || !h || h.clicks !== 1 || h.trash ||
        h.mode && a.abilityMode !== h.mode) continue
    const extra = !draw && !!h.draw
    if (draw && (!wanted || h.draw !== wanted)) continue
    if (extra && (!banking || !h.repeat || h.fromCounters || h.drawPerPower || h.draw !== 1 ||
        runner.hand.length > runner.handSize || runner.deck <= Math.max(6, runner.handSize) ||
        !availableDraws(x))) continue
    const amount = h.fromCounters ? Math.min(h.credits, counters(source, 'credit')) : h.credits
    if (amount > gain || extra && amount === gain && use === best) {
      gain = amount
      use = { ...option, score: Math.max(best.score, option.score) }
    }
  }
  if (banking && !draw && use === best && reward && runner.deck > Math.max(6, runner.handSize) &&
      runner.hand.length <= runner.handSize && availableDraws(x)) {
    const paidDraw = options.find(p => p.action.kind === 'draw' && p.score >= 0)
    if (paidDraw) return { ...paidDraw, score: best.score }
  }
  return use
}

// Cash below the reserve costs clicks to replace before the next run.
// Count only the part of this purchase that actually spends the reserve.
function reserveSpent(x: Context, fee: number, reserve: number, cash = x.v.runner.credits) {
  return x.opponent?.list ? Math.max(0, fee - Math.max(0, cash - reserve)) : 0
}

// Compare a planned trash with leaving the card, using the same
// value at access and the bank left after paying for passage.
export const leaveValue = 0.7
export function paidTrash(x: Context, value: number, fee: number, cash: number, denial = 0) {
  const { trash } = x.runnerStyle()
  const saving = denial ? 0 : 1.25 * reserveSpent(x, fee, 6, cash)
  return value + denial + (trash ? 3 : 0) + (fee === 0 ? 3 : 0) - (cash < fee + 3 ? 1 : 0) -
    fee * (trash ? 0.75 : 1.05) - saving
}

export function priceSetup(x: Context, a: Action, value: Plan): Plan {
  if (x.v.phase !== 'action' || !x.opponent?.list || a.kind !== 'play' || !a.id ||
      value.score <= 0 || value.prize || a.runTargets?.length) return value
  const cost = a.installCost ?? a.creditCost ?? 0
  if (!cost || engineCards.has(a.id) || cards[a.id]?.type === 'event' || runnerTraits.income.has(a.id)) return value
  // Keep the legal offer in the planner. A concrete steal can justify
  // spending the last credits on a breaker even when idle setup cannot.
  return { ...value, score: Math.max(0, value.score - 0.22 * cost - 0.95 * reserveSpent(x, cost, 7)) }
}
