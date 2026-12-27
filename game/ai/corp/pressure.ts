import { cards } from '../../catalog.ts'
import type { CardHints } from '../../engine/cardHints.ts'
import { cardHints } from '../../registry.ts'
import type { Context } from '../context.ts'
import { welcomesTags } from '../decks.ts'
import { remainingDeck } from '../remaining.ts'
import { counters, isAgenda, left, plan, skip, spec } from '../shared.ts'
import { corpTraits } from '../traits.ts'
import { revealRisk } from './revealRisk.ts'
import { scoringDefense } from './defense.ts'

type Ambush = Extract<CardHints['optional'], { kind: 'ambush' }>

// Estimate the best basic clear using installed, single-use alternatives.
// Only a terminal play gives the Runner another start-of-turn window.
export function clearWindow(x: Context, count: number, nextTurn: boolean, credits = x.v.runner.credits) {
  let clicks = nextTurn ? 4 : x.v.runner.clicks
  const tools = x.v.rig.filter(t => !t.facedown && !t.suppressed)
  for (const t of tools)
    if (nextTurn && count && cardHints[t.id!]?.clearTag === 'startPower' && counters(t, 'power')) count--
  for (const gain of [true, false]) {
    for (const t of tools) {
      const tool = cardHints[t.id!]?.clearTag
      if (!tool || tool === 'startPower' || (tool.clicks > 0) !== gain || !count || !clicks) continue
      clicks += tool.clicks
      credits += tool.credits
      count--
    }
  }
  while (count && clicks >= 1 + Math.max(0, 2 - credits)) {
    clicks -= 1 + Math.max(0, 2 - credits)
    credits = Math.max(0, credits - 2)
    count--
  }
  return { left: count, clicks }
}

// Keep a paid stop against a winning steal and the credits that turn an
// installed agenda into a score. Do not reserve for already exposed sites.
function losesWindow(x: Context, bank: number, after: number) {
  const r = x.v.runner
  if (x.roots.some(f => {
    if (!isAgenda(f)) return false
    const needed = left(f)
    const spare = 3 - needed
    return spare >= 0 && needed <= bank + spare && needed > after + spare
  })) return true
  return (x.v.active === 'corp' || r.clicks > 0) && x.v.servers.some(s =>
    s.ice.some(t => !t.rezzed) && x.strategy.breach(s)?.win &&
    scoringDefense(x, s, bank).stop && !scoringDefense(x, s, after).stop)
}

// A tag in isolation does not enable a targetless operation. This also
// filters copies still in R&D when estimating the pressure to clear.
function payoff(x: Context, id: string, count: number, bank: number) {
  if (!count) return false
  const h = cardHints[id]
  if (h?.advancement === 'discountPerTag') {
    const needed = (cards[id].advancement ?? 0) - count
    return needed <= 2 && needed <= bank + 2 - needed
  }
  if ((cards[id].cost ?? 0) > bank + 2) return false
  const { rig, runner, servers } = x.v
  switch (h?.tagTarget) {
    case 'hardwareOrProgram': return rig.some(t => ['hardware', 'program'].includes(spec(t)?.type))
    case 'resource': return rig.some(t => spec(t)?.type === 'resource')
    case 'ice': return servers.some(s => s.ice.some(t => !t.rezzed))
    case 'stolenAgenda': return runner.scored.some(t => isAgenda(t) && (spec(t).points ?? 0) <= Math.min(count, bank + 2))
    case 'advanceAgenda': return count >= 2 && x.roots.some(t => isAgenda(t) && left(t) > 0)
    default: return !!h?.tagDamage || (corpTraits.tagPayoff.has(id) && !corpTraits.income.has(id))
  }
}

// Compare what the *additional* tags buy. At the terminal prompt the
// base tags already landed. Earlier plans must include them exactly once.
export function buyTags(x: Context, before: number, extra: number, bank: number, cost: number, nextTurn: boolean, spent?: string) {
  const { corp: c, runner: r, rig } = x.v
  const opponent = x.opponent
  if (!opponent?.list) return true
  const after = bank - cost
  const base = clearWindow(x, before, nextTurn), boosted = clearWindow(x, before + extra, nextTurn)
  const live = c.hand.filter(f => f.uid !== spent)
  // Two spare clicks can fund one operation. Don't spend the money
  // needed for a hit that the current tags already support.
  if (base.left && live.some(f => cardHints[f.id!]?.tagDamage && payoff(x, f.id!, base.left, bank) &&
      !payoff(x, f.id!, boosted.left, after))) return false
  if (losesWindow(x, bank, after)) return false
  if (live.some(f => {
    const id = f.id!, damage = cardHints[id]?.tagDamage
    if (!payoff(x, id, boosted.left, after)) return false
    return !payoff(x, id, base.left, bank) ||
      (damage?.perTag && boosted.left > base.left && base.left < damage.max)
  })) return true

  // A listed payoff can force clears even before it reaches HQ. Account
  // for spent copies and avoid treating every tagged deck as vulnerable.
  if (boosted.clicks === base.clicks && !boosted.left) return false
  const pool = remainingDeck(x.v)
  if (base.left) {
    // A fixed hit already works. Per-tag damage can still grow, even
    // when the next copy must come from a draw. Keep its full play cost.
    return !!pool && boosted.left > base.left && Object.keys(pool).some(id => {
      const hit = cardHints[id]?.tagDamage
      return pool[id] && hit?.perTag && hit.max > base.left && (cards[id].cost ?? 0) <= after
    })
  }
  const pressure = (id: string) => payoff(x, id, before + extra, after)
  const threat = live.some(t => pressure(t.id!)) || x.roots.some(t => pressure(t.id!)) ||
    !!pool && Object.keys(pool).some(id => pool[id] && pressure(id))
  const tolerates = welcomesTags(r.identity.id, id => !!opponent.possible(id) ||
    rig.some(t => t.id === id && !t.facedown && !t.suppressed))
  const vulnerable = rig.some(t => spec(t)?.type === 'resource' && !t.facedown)
  if (!threat && (tolerates || !vulnerable)) return false
  return (threat && boosted.left > 0) || (base.clicks - boosted.clicks >= 2 && (after >= 2 || threat))
}

// The first payout has already landed. Do the extra credits buy the
// Runner a full clear or a reachable winning breach?
export function shareIncome(x: Context, amount: number) {
  const { runner: r, corp: c, servers } = x.v
  if (x.opponent?.list) {
    if (r.tags && clearWindow(x, r.tags, true).left && !clearWindow(x, r.tags, true, r.credits + amount).left)
      return skip
    for (const s of servers) {
      const agenda = s.root.find(isAgenda)
      if (agenda && x.v.active === 'corp' && !x.v.run) {
        const funds = c.credits + amount
        const after = { ...x, v: { ...x.v, corp: { ...c, credits: funds }, runner: { ...r, credits: r.credits + amount } } }
        const risk = revealRisk(after, s, agenda, scoringDefense(after, s, funds), funds)
        if (risk > revealRisk(x, s, agenda, scoringDefense(x, s, c.credits), c.credits)) return skip
      }
      if (!s.ice.length || !x.strategy.breach(s)?.win) continue
      const guard = scoringDefense(x, s, c.credits + amount)
      if (!guard.stop && guard.tax > r.credits && guard.tax <= r.credits + amount) return skip
    }
  }
  return plan(5, 'Take the extra income while it keeps the defense intact.')
}

export function paidAmbush(x: Context, offer: Ambush) {
  const { corp: c, runner: r, focus, run, rig } = x.v
  let hit = (offer.base ?? 0) + (offer.perAdvancement ? counters(focus) : 0)
  if (offer.net && run) {
    for (const t of rig)
      if (!t.facedown && !t.suppressed && cardHints[t.id!]?.preventRunNetWithPower)
        hit = Math.max(0, hit - counters(t, 'power'))
  }
  if (hit && !(offer.preventWithClicks && r.clicks) && (hit > r.hand.length || (offer.core && hit > r.handSize)))
    return plan(10, 'Pay for damage that can flatline the Runner.')
  if (hit && (!x.opponent?.list || !losesWindow(x, c.credits, c.credits - offer.cost)))
    return plan(5, 'Damage the grip or force the Runner to spend their remaining clicks.')
  if (offer.tags && buyTags(x, r.tags ?? 0, offer.tags, c.credits, offer.cost, false))
    return plan(5, 'Force costly tag removal or keep a tag for the next turn.')
  return skip
}
