import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { hasServerStealTax, serverStealTax } from '../serverSteal.ts'
import { stealFee, type StealBudget } from './targets.ts'
import { trashQuote } from './accessResult.ts'
import { counters, plan, skip, type Plan } from '../shared.ts'
import { traceFunds, tracePrice } from '../traceFunds.ts'

// Quote only the defenses in this reply. The bank is net of ice
// and root rezzes. A supplied boost includes any trace-only credits.
export function accessTrace(x: Context, site: Server, bank: number, boost?: number) {
  let guard: Face | undefined, base = 0, bonus = 0
  for (const f of site.root) {
    if (!f.rezzed || f.suppressed) continue
    const id = f.id ?? f.seenId, h = id && cardHints[id]
    if (!h) continue
    bonus += h.rootTrace ?? 0
    if (h.restrictAccessTrace === undefined || guard && base >= h.restrictAccessTrace) continue
    guard = f.id ? f : { ...f, id }
    base = h.restrictAccessTrace
  }
  if (!guard) return
  const { link, corp, traceOnly } = traceFunds(x.v)
  const tie = Math.max(0, base + bonus - link + (boost ?? bank + corp))
  // Bad publicity is spent first. Only trace-only counters reduce the
  // cost to the purse shared by breaking, trashing and stealing.
  const price = (temporary: number) => tracePrice(tie, temporary, traceOnly)
  return { guard, tie, price }
}

// Do not reuse dedicated recurring credits in a later projected visit.
export function spendTracePool(rig: Face[], amount: number) {
  if (!amount) return rig
  return rig.map(f => {
    if (!amount || f.suppressed || f.facedown || !cardHints[f.id!]?.tracePool) return f
    const credit = counters(f, 'credit'), n = Math.min(credit, amount)
    amount -= n
    return { ...f, counters: { ...f.counters, credit: credit - n } }
  })
}

type Route = {
  bankAtSuccess: number
  runCredits: number
  spent: number
  noSpend: boolean
}

export function payTrace(b: StealBudget, trace: ReturnType<typeof accessTrace>, temporary: number, locked: boolean) {
  if (!trace?.tie) return b
  const price = trace.price(temporary)
  if (locked || price > b.credits + b.runCredits) return
  return { ...b, credits: b.credits - Math.max(0, price - b.runCredits),
    runCredits: Math.max(0, b.runCredits - price) }
}

// An ordinary run has two possible payoffs: reach the prize, or
// remove a defense. Only the first deserves the server's agenda
// value. Use the same trash price and willingness as the live offer.
export function defendedBreach(x: Context, s: Server, start: StealBudget, route: Route,
    income: number, risk: number) {
  const guards = (f: Face) => f.rezzed && !f.suppressed && hasServerStealTax(f.id!)
  const success = income > 0 ? plan(income - Math.max(0, risk), 'Earn credits on a successful run.') : skip
  let removal: Plan | undefined
  function strip(f: Face, budget: StealBudget) {
    removal ??= success
    // Never count a hypothetical install as an opportunity to trash
    // a card from the concealed hand or one immediately recoverable.
    if (f.uid === '?install') return
    const trash = trashQuote(x, f, budget)
    if (!trash || route.noSpend && trash.cost) return
    const value = trash.value - 0.58 * (route.spent + start.credits - budget.credits) - Math.max(0, risk)
    if (value > removal.score) removal = plan(value, 'Remove the protection before running again.')
  }
  const trace = accessTrace(x, s, route.bankAtSuccess)
  if (trace?.tie) strip(trace.guard, start)
  const budget = payTrace(start, trace, route.runCredits, route.noSpend)
  if (!budget) return { removal }
  if (s.root.some(guards) &&
      (stealFee(x, 0, s) > budget.credits + budget.runCredits ||
        serverStealTax(s, 'clicks') > budget.clicks ||
        serverStealTax(s, 'net') + serverStealTax(s, 'grip') > budget.hand ||
        serverStealTax(s, 'copy') && !x.v.runner.scored.length)) {
    for (const f of s.root) if (guards(f)) strip(f, budget)
    return { removal }
  }
  return { budget, removal }
}
