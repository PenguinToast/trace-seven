import { cards } from '../../catalog.ts'
import { projectedAccesses } from '../../engine/accessHints.ts'
import { cardHints } from '../../registry.ts'
import type { Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { remainingDeck } from '../remaining.ts'
import { counters, remote, stealValue, threat } from '../shared.ts'
import { acceptTag } from './tags.ts'
import { scoreWindow } from './scoreWindow.ts'
import { paySteal, stealFee, type StealBudget } from './targets.ts'

// An installed source might need its own run. A future event can
// justify drawing or rebuilding, but never widens this breach.
function betterBreach(x: Context) {
  const { v } = x
  const wider = (id: string) => cardHints[id]?.access || cardHints[id]?.alternateAccess
  if (v.runner.hand.some(f => wider(f.id!)) || v.rig.some(f => wider(f.id!))) return true
  const stack = remainingDeck(v)
  return !!stack && Object.keys(stack).some(id => stack[id] && wider(id))
}

export function accessWidth(x: Context, s: Server, via: string, budget: StealBudget, free = false) {
  const alternate = cardHints[via]?.alternateAccess
  if (alternate?.breach === 'hq') s = x.server('hq')!
  else if (alternate) return 1 + (threat(x.v) >= (alternate.threat ?? 0) ? alternate.bonus : 0)
  return projectedAccesses(x.v, s, cardHints, 1, {
    via, credits: budget.credits,
    usable(id) {
      const hint = cardHints[id], cost = hint?.optional
      if (free && hint?.access?.cost) return false
      return cost?.kind !== 'tag' || cost.benefit !== 'access' || acceptTag(x, budget)
    },
  })
}

// Late in a game many unaccounted agendas can be concentrated in HQ.
// Hidden ice and upgrades can't hold those points. Allow one slot per
// unknown remote and keep facedown Archives cards in the sample.
export function hqDensity(x: Context, budget?: StealBudget) {
  const { opponent, v: { corp, runner } } = x
  if (!opponent?.list || !corp.hand.length || !corp.deck || runner.goal - runner.points > 3) return 0
  const { prizes, slots } = winningPool(x, budget)
  return slots ? prizes / slots * (1 - (opponent.held?.length ?? 0) / corp.hand.length) : 0
}

function winningPool(x: Context, budget?: StealBudget) {
  const { v: { corp, runner, servers } } = x, opponent = x.opponent!
  const fee = stealFee(x)
  const wins = (id: string) => cards[id].type === 'agenda' && stealValue(id) >= runner.goal - runner.points &&
    (!budget || !!paySteal(x, budget, id, fee))
  let slots = 0, prizes = 0
  for (const id in opponent.list) {
    const copies = opponent.possible(id)
    slots += copies
    if (copies && wins(id)) prizes += copies
  }
  for (const s of servers) {
    for (const f of s.ice) if (!f.id) slots--
    const roots = s.root.filter(f => !f.id).length
    slots -= Math.max(0, roots - Number(remote(s)))
  }
  if (slots < corp.deck + corp.hand.length) return { slots: 0, prizes: 0, wins }
  for (const id of x.rd ?? []) if (id) {
    slots--
    if (wins(id)) prizes--
  }
  // Revealed HQ prizes already get a separate valuation. Estimate only
  // the unknown part of the hand, including on a second random access.
  const held = opponent.held ?? []
  for (const id of held) if (wins(id)) prizes--
  slots -= held.length
  return { slots, prizes: prizes < 0 || slots < prizes ? 0 : prizes, wins }
}

// With a possible loss before the next turn, a *different* agenda
// from a central can end the game first. Reserve the card the Corp
// would score. It cannot be the out we hope to find on this breach.
export function raceChance(x: Context, s: Server, via: string, budget: StealBudget) {
  const { v, opponent } = x
  if (!opponent?.list || v.runner.goal - v.runner.points > 3 || v.corp.goal - v.corp.points > 3) return 0
  const h = cardHints[via], pile = h?.alternateAccess?.breach ?? s.id
  if (h?.matchCostLimit || h?.bottomAccess || pile !== 'rd' && pile !== 'hq') return 0
  const size = pile === 'rd' ? v.corp.deck : v.corp.hand.length
  if (!size) return 0
  const width = Math.min(size, accessWidth(x, s, via, budget))
  const blind = pile === 'rd' ? width - (x.rd?.slice(0, width).filter(Boolean).length ?? 0) :
    width * (1 - (opponent.held?.length ?? 0) / size)
  if (blind <= 0) return 0
  const pool = winningPool(x, budget)
  if (!pool.prizes) return 0
  let best = 0
  for (const t of v.servers) {
    if (!remote(t) || !t.root.length) continue
    const window = scoreWindow(x, t)
    const hidden = !t.root.some(f => f.id && cards[f.id].type === 'agenda')
    const slots = pool.slots - Number(hidden)
    if (!window.wins || slots <= 0) continue
    let chance = 0
    for (const a of window.candidates) {
      if (a.points + v.corp.points < v.corp.goal) continue
      const prizes = pool.prizes - Number(hidden && pool.wins(a.id))
      chance += a.ready * (1 - (1 - Math.min(1, prizes / slots)) ** blind)
    }
    best = Math.max(best, chance)
  }
  return best
}

export function canTakePoints(x: Context, s: Server, budget: StealBudget) {
  const fee = stealFee(x, 0, s)
  for (const id in x.opponent?.list) {
    if (cards[id].type === 'agenda' && stealValue(id) && x.opponent!.possible(id) &&
        paySteal(x, budget, id, fee, s)) return true
  }
  return false
}

// Conditional on finding an agenda. A steal can win immediately, while
// the Corp would still need a scoring window. No guess at HQ or R&D order.
export function closingPressure(x: Context, s: Server, via: string, budget: StealBudget, freshness = 1) {
  const { opponent, v: { corp, runner } } = x
  const hint = cardHints[via]
  if (!opponent?.list || hint?.skipsCentralAccess) return 0
  const pile = hint?.alternateAccess?.breach ?? s.id
  if (pile === 'hq' ? !corp.hand.length : pile !== 'rd' || !corp.deck) return 0
  const fee = stealFee(x)
  let total = 0, steals = 0, scores = 0
  for (const id in opponent.list) {
    const card = cards[id]
    if (card.type !== 'agenda') continue
    const copies = opponent.possible(id)
    total += copies
    if (!copies || !paySteal(x, budget, id, fee)) continue
    if (runner.points + stealValue(id) >= runner.goal) steals += copies
    if (corp.points + (card.points ?? 0) >= corp.goal) scores += copies
  }
  if (!total) return 0
  // With no winning steal, an unchecked, advanced remote is more urgent.
  if (!steals && x.roots.some(f => !f.id && counters(f) && !x.m.checked?.includes(f.uid))) return 0
  if (!scores && steals) {
    const width = accessWidth(x, s, via, budget)
    const single = width === 1 || (pile === 'hq' ? corp.hand.length : corp.deck) === 1
    // Ahead on points, don't buy back the cost of a blind single if
    // the same list can rebuild for a deeper breach or a remote contest.
    if (single && (budget.credits + budget.afterRun < runner.credits || budget.hand < 3) && betterBreach(x)) return 0
    // When a single blind access empties several clicks' worth of cash,
    // price the chance of *finding* the win. Even if every agenda wins,
    // most cards can still miss. Known prizes are valued separately.
    if (single && runner.credits >= 3 && budget.credits + budget.afterRun <= 0)
      return pile === 'hq' ? hqDensity(x, budget) : Math.min(1, steals / corp.deck)
  }
  return freshness * Math.max(steals, scores * 0.6) / total
}
