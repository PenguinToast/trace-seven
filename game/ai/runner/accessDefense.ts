import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { hasServerStealTax, readyUpgrades, serverStealTax } from '../serverSteal.ts'
import { stealFee, type StealBudget } from './targets.ts'
import { trashQuote } from './accessResult.ts'
import { counters, plan, skip, spec, type Plan } from '../shared.ts'
import { traceFunds, tracePrice } from '../traceFunds.ts'

// Quote a tie against the largest boost after paying for the ice.
// A facedown card with no remembered identity is never a known lock.
export function accessTrace(x: Context, site: Server, bank: number) {
  let guard: Face | undefined, base = 0, bonus = 0, rez = 0
  for (const f of site.root) {
    if (f.suppressed) continue
    const id = f.id ?? f.seenId, h = id && cardHints[id]
    if (!h) continue
    if (f.rezzed) bonus += h.rootTrace ?? 0
    if (h.restrictAccessTrace === undefined) continue
    const named = f.id ? f : { ...f, id }
    const cost = f.rezzed ? 0 : spec(named)?.cost ?? 0
    if (cost > bank || guard && base - rez >= h.restrictAccessTrace - cost) continue
    guard = named
    base = h.restrictAccessTrace
    rez = cost
  }
  if (!guard) return
  const { link, corp, traceOnly } = traceFunds(x.v)
  const tie = Math.max(0, base + bonus - link + bank - rez + corp)
  // Bad publicity is spent first. Only trace-only counters reduce the
  // cost to the purse shared by breaking, trashing and stealing.
  const price = (temporary: number) => tracePrice(tie, temporary, traceOnly)
  return { guard, rez, tie, price }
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
  installable?: Set<string>
}

// An ordinary run has two possible payoffs: reach the prize, or
// remove a defense. Only the first deserves the server's agenda
// value. Use the same trash price and willingness as the live offer.
export function defendedBreach(x: Context, site: Server, start: StealBudget, route: Route,
    income: number, risk: number) {
  const guards = (f: Face) => f.rezzed && !f.suppressed && hasServerStealTax(f.id!)
  const success = income > 0 ? plan(income - Math.max(0, risk), 'Earn credits on a successful run.') : skip
  function quote(s: Server) {
    let budget = start, removal: Plan | undefined
    function strip(f: Face) {
      removal ??= success
      // A card the Corp can bring straight back from Archives has
      // no lasting removal value. Never count a hypothetical install
      // as an opportunity to trash a card from the concealed hand.
      if (!site.root.some(g => g.uid === f.uid)) return
      const trash = trashQuote(x, f, budget)
      if (!trash || route.noSpend && trash.cost) return
      const value = trash.value - 0.58 * (route.spent + start.credits - budget.credits) - Math.max(0, risk)
      if (value > removal.score) removal = plan(value, 'Remove the protection before running again.')
    }
    const trace = accessTrace(x, s, route.bankAtSuccess)
    if (trace?.tie) {
      strip(trace.guard)
      const price = trace.price(route.runCredits)
      if (route.noSpend || price > budget.credits + budget.runCredits) return { removal }
      budget = { ...budget, credits: budget.credits - Math.max(0, price - budget.runCredits),
        runCredits: Math.max(0, budget.runCredits - price) }
    }
    if (s.root.some(guards) &&
        (stealFee(x, 0, s) > budget.credits + budget.runCredits ||
          serverStealTax(s, 'clicks') > budget.clicks ||
          serverStealTax(s, 'net') + serverStealTax(s, 'grip') > budget.hand ||
          serverStealTax(s, 'copy') && !x.v.runner.scored.length)) {
      for (const f of s.root) if (guards(f)) strip(f)
      return { removal }
    }
    return { budget, removal }
  }
  if (route.installable) for (const id of route.installable) {
    if (!hasServerStealTax(id) && cardHints[id]?.restrictAccessTrace === undefined) continue
    const guard = { id, uid: '?install' }
    const restored = readyUpgrades({ ...site, root: [...site.root, guard] }, x, route.bankAtSuccess, true)
    const reply = quote(restored)
    if (!reply.budget) return reply
  }
  return quote(site)
}
