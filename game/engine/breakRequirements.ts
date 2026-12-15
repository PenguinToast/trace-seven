import type { Definition, Game, Piece, Value } from './api.ts'
import { joinMessages, msg, type Message } from './messages.ts'
import { clickAmount, type ActionTerms } from './actionTerms.ts'
import { needClicks, needCredits, paidTiming } from './requirements.ts'

export const noBreak = () => msg('Breaking is prevented.')
export const needHostIce = (g: Game, p: Piece) =>
  g.run?.ice === p.host ? undefined : msg('Only on the ice hosting this card.')

export function needIce(g: Game, phase: string) {
  if (phase === 'closed' && g.run?.phase === 'encounter-ice') return paidTiming(phase)
  if (phase !== 'encounter-ice' || !g.run?.ice) return msg('Only while encountering ice.')
}

export function needIceType(g: Game, type: string) {
  if (type && type !== 'all' && !g.subtype(g.run!.ice!, type)) return msg('Wrong ice subtype.')
}

export function needStrength(g: Game, p: Piece) {
  const required = g.strength(g.run!.ice!)
  if (required > g.strength(p)) return msg('Requires strength {0}.', required)
}

// Common to a manual interface, a planned break and non-breaker tools.
// The encounter menu already knows the remaining count and per-copy limit.
export function breakRestriction(g: Game, p: Piece, left?: number, max?: number) {
  const { ice, subs, flags } = g.run!
  if (!(left ?? subs.some(s => !s.broken && !s.fired))) return msg('No subroutines left to break.')
  if (flags['noBreak' + p.uid] || g.mod('preventBreak', ice!) || (max ?? g.breakLimit(ice!, p)) <= 0)
    return noBreak()
}

type Breaker = NonNullable<Definition['breaker']>

export const breakerValue = (g: Game, p: Piece, ice: Piece | undefined, v: number | Value) =>
  typeof v === 'number' ? v : v(g, p, ice)

export function interfaceReason(g: Game, b: Breaker, count: number) {
  return needIceType(g, b.type) ?? (count > 0 ? undefined : b.zeroBreaks ?? noBreak())
}

export function breakLabel(count: number) {
  if (!count) return msg('Break')
  return count === 1 ? msg('Break {0}', 1) : count >= 999 ? msg('Break any number') : msg('Break up to {0}', count)
}

export function printedBreak(g: Game, p: Piece, b: Breaker, phase: string) {
  if (b.breaks === 0) return // Card-owned modes supply their own costs and requirements.
  const ice = phase === 'encounter-ice' ? g.run?.ice : undefined
  // A dynamic price or batch can depend on ice the Runner hasn't seen.
  const count = ice || typeof b.breaks === 'number' ? breakerValue(g, p, ice, b.breaks) : 0
  const price = ice || typeof b.breakCost === 'number' ? Math.max(0, breakerValue(g, p, ice, b.breakCost)) : undefined
  const targetReason = needIce(g, phase) ?? breakRestriction(g, p) ?? interfaceReason(g, b, count)
  const reason = targetReason ?? needStrength(g, p) ?? needCredits(price!, g.money('runner', 'ability', p))
  const terms = { effect: breakLabel(count), cost: price === undefined ? undefined : msg('{0}₡', price) }
  return { count, price, terms, reason, targetReason }
}

// Ice abilities belong to the Corp. Restrictions on Runner cards don't
// apply, and a click price doesn't determine the number of subroutines.
export function iceBreakReason(g: Game, ice: Piece, cost: number) {
  if (g.run!.ice !== ice) return msg('Only while encountering this ice.')
  if (!g.run!.subs.some(s => !s.broken && !s.fired)) return msg('No subroutines left to break.')
  for (const type of g.blockedIceSubtypes ?? []) if (g.subtype(ice, type)) return noBreak()
  if (g.mod('nonBreaker', ice) || g.breakLimit(ice, ice) <= 0) return noBreak()
  return cost >= 0 ? needCredits(cost, g.money('runner')) : needClicks(-cost, g.runner.clicks)
}

export function printedIceBreak(g: Game, p: Piece, d: Definition, phase: string) {
  const price = d.iceBreakCost
  if (price === undefined) return
  const count = d.iceBreakCount ?? 1
  const reason = needIce(g, phase) ?? iceBreakReason(g, p, price)
  const terms = { effect: breakLabel(count), cost: price < 0 ? clickAmount(-price) : msg('{0}₡', price) }
  return { count, price, terms, reason }
}

export function outsideBoost(g: Game, p: Piece) {
  const retained = !!g.run && !!g.mod('retainBoost', p)
  return { retained, duration: msg(retained ? 'this run' : 'expires immediately') }
}

export function withDuration(terms: ActionTerms, duration: Message) {
  return { ...terms, detail: terms.detail ? joinMessages([terms.detail, duration]) : duration }
}

// Counter and stealth pumps use the same duration as a pool-funded boost.
// Waiting for priority during an encounter doesn't make a boost expire early.
export const pumpTerms = (terms: ActionTerms) => (g: Game, p: Piece, phase: string) =>
  (phase === 'encounter-ice' || phase === 'closed' && g.run?.phase === 'encounter-ice')
    ? terms : withDuration(terms, outsideBoost(g, p).duration)

export function printedPump(g: Game, p: Piece, b: Breaker, phase: string, duration?: Message) {
  const ice = phase === 'encounter-ice' ? g.run?.ice : undefined
  const amount = breakerValue(g, p, ice, b.pump)
  if (amount <= 0) return
  const price = Math.max(0, breakerValue(g, p, ice, b.pumpCost))
  const reason = paidTiming(phase) ?? needCredits(price, g.money('runner', 'ability', p))
  const offer = { effect: msg('+{0} strength', amount), cost: msg('{0}₡', price) }
  const terms = duration ? withDuration(offer, duration) : pumpTerms(offer)(g, p, phase)
  return { amount, price, terms, reason }
}
