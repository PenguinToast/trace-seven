import { cards } from '../../catalog.ts'
import { projectedAccesses } from '../../engine/accessHints.ts'
import { cardHints } from '../../registry.ts'
import type { Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { combinations } from '../drawOdds.ts'
import { remainingDeck } from '../remaining.ts'
import { counters, remote, stealValue, threat } from '../shared.ts'
import { acceptTag } from './tags.ts'
import { scoreWindow } from './scoreWindow.ts'
import { payOnAccess, stealFee, type StealBudget } from './targets.ts'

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
  const site = x.server('hq')!
  return centralHit(x, site, winningPool(x, site, budget), 1)
}

function winningPool(x: Context, site: Server, budget?: StealBudget) {
  const { runner } = x.v, fee = stealFee(x, 0, site)
  return unknownPrizes(x, id => cards[id].type === 'agenda' && stealValue(id) >= runner.goal - runner.points &&
    (!budget || !!payOnAccess(x, budget, id, fee, site)))
}

function unknownPrizes(x: Context, wins: (id: string) => boolean) {
  const { v: { corp, servers } } = x, opponent = x.opponent!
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

function unknownHit(x: Context, site: Server, slots: number, prizes: number, width: number) {
  if (!width || slots <= 0 || prizes <= 0) return 0
  prizes = Math.min(prizes, slots)
  const c = x.v.corp
  const hit = (n: number) => {
    let miss = 1
    for (let i = 0; i < n && i < slots && miss; i++) miss *= 1 - prizes / (slots - i)
    return 1 - miss
  }
  if (site.id === 'rd') {
    const n = Math.min(c.deck, width)
    return hit(n - (x.rd?.slice(0, n).filter(Boolean).length ?? 0))
  }
  // First sample how many random accesses land on unknown hand
  // slots. Only those slots sample the unlocated prizes.
  const size = c.hand.length, n = Math.min(size, width)
  const known = x.opponent?.held?.length ?? 0
  if (!known) return hit(n)
  let sum = 0
  for (let k = Math.max(1, n - known); k <= Math.min(n, size - known); k++)
    sum += combinations(size - known, k) * combinations(known, n - k) * hit(k)
  return sum / combinations(size, n)
}

// An agenda likely to be on the table is less likely to be on a
// central. Condition on one root so two reads can't reserve the
// same copy twice. Use the most likely location of a payable prize.
function placement(x: Context, pool: ReturnType<typeof unknownPrizes>) {
  let placed: number | undefined
  for (const s of x.v.servers) {
    if (!remote(s) || !s.root.some(f => !f.id)) continue
    const visible = s.root.some(f => f.id && cards[f.id].type === 'agenda')
    const read = scoreWindow(x, s)
    let n = 0, total = 0
    if (!visible && read.inventory) for (const [id, copies] of read.inventory) {
      total += copies
      if (pool.wins(id)) n += copies
    }
    placed = Math.max(placed ?? 0, total ? read.agenda * n / total : 0)
  }
  return placed
}

function centralHit(x: Context, site: Server, pool: ReturnType<typeof unknownPrizes>, width: number) {
  const { slots, prizes } = pool
  if (!width || !prizes) return 0
  const placed = placement(x, pool)
  if (placed === undefined) return unknownHit(x, site, slots, prizes, width)
  return (1 - placed) * unknownHit(x, site, slots - 1, prizes, width) +
    placed * unknownHit(x, site, slots - 1, prizes - 1, width)
}

// Ordered accesses condition on the same possible missing prize as
// the calculation for at least one hit across the whole breach.
export function unknownAgendaPool(x: Context) {
  const pool = unknownPrizes(x, id => cards[id].type === 'agenda')
  return { slots: pool.slots, prizes: pool.prizes, placed: placement(x, pool) }
}

// Freeze the unknown part of a central breach before following any
// hypothetical ice assignment. Known accesses have a separate value.
export function unknownAgendaHit(x: Context, site: Server) {
  const pool = unknownPrizes(x, id => cards[id].type === 'agenda')
  const odds = new Map<number, number>()
  return (width: number) => {
    let p = odds.get(width)
    if (p === undefined) {
      p = centralHit(x, site, pool, width)
      odds.set(width, p)
    }
    return p
  }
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
  const pool = winningPool(x, x.server(pile)!, budget)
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
      chance += a.ready * unknownHit(x, x.server(pile)!, slots, prizes, width)
    }
    best = Math.max(best, chance)
  }
  return best
}

export function canTakePoints(x: Context, s: Server, budget: StealBudget) {
  const fee = stealFee(x, 0, s)
  for (const id in x.opponent?.list) {
    if (cards[id].type === 'agenda' && stealValue(id) && x.opponent!.possible(id) &&
        payOnAccess(x, budget, id, fee, s)) return true
  }
  return false
}

// Price one funded win. A chance of intercepting the Corp's
// points is worth less since they still need time to score them.
export function closingValue(x: Context, site: Server, via: string, budget: StealBudget, tax = 0) {
  if (!x.opponent?.list) return 0
  const hint = cardHints[via], pile = hint?.alternateAccess?.breach ?? site.id
  if (hint?.skipsCentralAccess || hint?.matchCostLimit || hint?.bottomAccess ||
      pile !== 'rd' && pile !== 'hq') return 0
  const { corp, runner } = x.v, s = x.server(pile)!
  const size = pile === 'rd' ? corp.deck : corp.hand.length
  if (!size) return 0
  const width = Math.min(size, accessWidth(x, site, via, budget, true))
  const win = centralHit(x, s, winningPool(x, s, budget), width)
  const fee = stealFee(x, 0, s)
  const pool = unknownPrizes(x, id => cards[id].type === 'agenda' &&
    (cards[id].points ?? 0) + corp.points >= corp.goal && !!payOnAccess(x, budget, id, fee, s))
  const block = centralHit(x, s, pool, width)
  if (!win && !block) return 0
  if (!win && x.roots.some(f => !f.id && counters(f) && !x.m.checked?.includes(f.uid))) return 0
  if (!block && width === 1 && (budget.credits + budget.afterRun < runner.credits || budget.hand < 3) &&
      betterBreach(x)) return 0
  // Keep the previous 2.5 priority at typical 20% agenda density.
  // Only winning ends the game before we have to rebuild the bank.
  return 12.5 * Math.max(win, 0.6 * block) + win * Math.min(3, Math.max(0, 0.6 * tax))
}
