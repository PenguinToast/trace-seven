import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Opponent } from '../opponent.ts'
import type { Context } from '../context.ts'
import { afterRunIncome, publicRunCredits } from '../runEconomy.ts'
import { isAgenda, left, spec, stealValue } from '../shared.ts'
import { engineCards } from '../traits.ts'
import type { scoringDefense } from './defense.ts'

// Only one event can start the run. Discount the cost by the chance
// of a rebate in an unknown grip, never by every copy on the list.
function runRebate(x: Context, opponent: NonNullable<Opponent>, s: Server, toll: number, price: number) {
  const { runner } = x.v
  let copies = 0, savings = 0
  for (const id in opponent.list) {
    const income = cardHints[id]?.runIncome
    if (!income) continue
    const fee = cards[id].cost ?? 0
    // Money on success can pay a steal fee but cannot get through ice.
    const upfront = Math.max(toll, price - (income.success ?? 0))
    if (fee + Math.max(0, upfront - (income.funding ?? 0)) > runner.credits + 3) continue
    const n = opponent.possible(id)
    savings += n * (Math.min(price, income.funding ?? 0) + (income.success ?? 0) + afterRunIncome(id, s) - fee)
    copies += n
  }
  if (!copies) return 0
  let miss = 1
  for (let i = 1; i <= runner.hand.length; i++) miss *= Math.max(0, 1 - copies / (runner.deck + i))
  return (1 - miss) * savings / copies
}

// A contest can cost a setup turn even when the remote isn't safe.
// Keep the score payable if ignored and don't offer a winning steal.
export function forceContest(
  x: Context, s: Server, f: Face, guard: ReturnType<typeof scoringDefense>, reserve: number, advances: number,
) {
  const { opponent, v: { corp: c, runner: r } } = x
  if (!opponent?.list || x.v.phase !== 'action' || !c.hand.includes(f) || x.roots.some(isAgenda) ||
      r.points + stealValue(f.id!) >= r.goal) return false
  const toll = guard.toll - publicRunCredits(x.v, s)
  const steal = cardHints[f.id!]?.stealCost
  const first = toll + (steal?.credits ?? 0)
  if (first < 4) return false
  const burden = first - runRebate(x, opponent, s, toll, first) + (steal?.clicks ?? 0)
  // Two runs leave six clicks for basic credits. Forcing four of them
  // into rebuilding is worth a second attempt with the same rezzed ice.
  if (toll >= 5 && burden + toll >= r.credits + 4 &&
      c.hand.some(t => t !== f && isAgenda(t) && left(t) <= Math.min(5, reserve - guard.paid))) return true
  // A run and two clicks of funding interrupt setup on their own.
  // Without a follow-up, avoid paying to reveal the scoring attempt
  // unless ignoring it would lose the game.
  if (burden < r.credits + 2) return false
  if (c.points + (spec(f).points ?? 0) >= c.goal) return true
  return !advances && Object.keys(opponent.list).some(id => opponent.possible(id) &&
    (engineCards.has(id) || cardHints[id]?.access || cardHints[id]?.discount))
}
