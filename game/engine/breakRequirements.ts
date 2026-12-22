import { central, centralIds } from './state.ts'
import { nativeBreakers } from './native.ts'
import { nativeTarget } from './nativeBreakers.ts'
import { registry, type Definition, type Game, type Piece, type Value } from './api.ts'
import { catalogKey, joinMessages, msg, type Message } from './messages.ts'
import { clickAmount, type ActionTerms } from './actionTerms.ts'
import { def, hasPrintedType, programLocked } from './pieces.ts'
import { declarationPrints, declarationReason, iceAbilityLock } from './persistentChoices.ts'
import { iceBreakRestriction, namedReason, needClicks, needPayment, paidTiming, sourcedReason } from './requirements.ts'

const noBreak = () => msg('Breaking is prevented.')
export const needHostIce = (g: Game, p: Piece) =>
  g.run?.ice === p.host ? undefined : msg('Only on the ice hosting this card.')

export function needIce(g: Game, phase: string) {
  if (phase === 'closed' && g.run?.phase === 'encounter-ice') return paidTiming(phase)
  if (phase !== 'encounter-ice' || !g.run?.ice) return msg('Only while encountering ice.')
}

export function needIceType(g: Game, type: string, ice = g.run!.ice!) {
  if (type && type !== 'all' && !g.subtype(ice, type)) return msg('Wrong ice subtype.')
}

// A card can specify a fixed ceiling instead of matching its own strength.
// Quote the actual check and name only external effects widening the gap.
export function needStrength(g: Game, p: Piece, ceiling?: number) {
  const ice = g.run!.ice!
  const sources: Piece[] = []
  const required = g.strength(ice, (source, amount) => {
    if (source !== ice && amount > 0) sources.push(source)
  })
  const available = ceiling ?? g.strength(p, (source, amount) => {
    if (source !== p && amount < 0) sources.push(source)
  })
  if (nativeBreakers ? nativeTarget('strength', required, available) : required <= available) return
  const gap = ceiling === undefined ? msg('Requires strength {0}.', required) : msg('Requires ice with strength {0} or less.', ceiling)
  const lasting = declarationPrints(g, 'strengthen', ice, p)
  return namedReason(gap, g.attribution(p, sources, lasting))
}

function breakModifier(g: Game, key: 'nonBreaker' | 'preventBreak', target: Piece, p: Piece) {
  const sources: Piece[] = []
  if (!g.mod(key, target, undefined, (source, amount) => { if (amount > 0) sources.push(source) })) return
  const reason = key === 'nonBreaker' ? msg('Only icebreakers can break subroutines.') : msg('Runner cards can’t break subroutines on this ice.')
  return sourcedReason(g, reason, sources, p)
}

const printedLimit = msg('This card can’t break the remaining printed subroutines.')

// Target protection and source restrictions exist outside encounters too,
// for example when inspecting a tool linked to a piece of ice.
export function iceProtection(g: Game, p: Piece, ice: Piece) {
  if (['sentry', 'code gate', 'barrier'].some(type => g.flags['blockSubtype:' + type] && g.subtype(ice, type))) return noBreak()
  if (p.owner === 'runner') return breakModifier(g, 'preventBreak', ice, p)
}

export function cardBreakLock(g: Game, p: Piece) {
  if (programLocked(g, p, def(p).conditionalBreak)) return msg('Cannot use this program during this run.')
  if (g.run?.flags['noBreak' + p.uid]) return declarationReason(g, 'breakLock', p) ?? noBreak()
  if (!hasPrintedType(p, 'icebreaker')) return breakModifier(g, 'nonBreaker', p, p)
}

// Common to a manual interface, a planned break and non-breaker tools.
// The encounter menu already knows the remaining count and per-copy limit.
export function breakRestriction(g: Game, p: Piece, left?: number, max?: number) {
  const { ice, subs } = g.run!
  if (!(left ?? subs.some(s => !s.broken && !s.fired))) return msg('No subroutines left to break.')
  if (g.run!.boosts.noBreak) return noBreak()
  if ((def(ice!).noAIBreak || def(ice!).denyAI?.(g, ice!)) && g.subtype(p, 'ai')) return msg('AI programs cannot break this ice.')
  const prevented = iceProtection(g, p, ice!) ?? cardBreakLock(g, p)
  if (prevented) return prevented
  if ((max ?? g.breakLimit(ice!, p)) <= 0) return sourcedReason(g, printedLimit, ice!, p)
}

type Breaker = NonNullable<Definition['breaker']>
type Interface = Pick<Breaker, 'type' | 'target'>
export type BreakCheck = (g: Game, p: Piece) => Message | undefined

export const breakerValue = (g: Game, p: Piece, ice: Piece | undefined, v: number | Value) =>
  typeof v === 'number' ? v : v(g, p, ice)

// Can also inspect a public candidate before the encounter (e.g. Rime).
// The restriction is created by Cyber-Cypher’s install ability. Turning a
// facedown program faceup never creates that restriction.
function canUseChosenServer(g: Game, p: Piece) {
  const chosen = !!(g.run && p.marks['server:' + g.run.server])
  const restricted = !chosen && Object.keys(p.marks).some(k => k.startsWith('server:'))
  return nativeBreakers ? nativeTarget('chosenServer', +chosen, +restricted) : chosen || !restricted
}

export function interfaceReason(g: Game, p: Piece, ice: Piece, b: Interface) {
  const subtype = needIceType(g, b.type, ice)
  if (subtype) return subtype
  const target = def(p).breakTarget?.(g, p, ice)
  if (target) return target
  if (b.target === 'host' && p.host !== ice) return msg('Only on the ice hosting this card.')
  if (b.target === 'chosenServer' && !canUseChosenServer(g, p)) return msg('Only on the chosen server.')
  if (b.target === 'zero') {
    const required = g.strength(ice)
    if (!(nativeBreakers ? nativeTarget('zero', required) : required <= 0)) return msg('Requires ice with strength {0} or less.', 0)
  }
  if (b.target === 'equal') {
    const required = g.strength(ice), strength = g.strength(p)
    if (!(nativeBreakers ? nativeTarget('equal', required, strength) : required === strength)) return msg('Requires strength {0}.', required)
  }
  if (b.target === 'central' && !(nativeBreakers ? nativeTarget('central', centralIds.indexOf(ice.server!)) : central(ice.server)))
    return msg('Central server only.')
  if (b.target === 'outermost' || b.target === 'innermost') {
    const site = g.servers.find(s => s.id === ice.server)
    if (nativeBreakers ? !nativeTarget(b.target, site?.ice.indexOf(ice) ?? -1, site?.ice.length)
      : ice !== site?.ice.at(b.target === 'outermost' ? -1 : 0))
      return b.target === 'outermost' ? msg('Outermost') : msg('Innermost')
  }
  if (b.target === 'marked' && !g.flags['mark:' + ice.server])
    return msg('Only on the marked server.')
  if (b.target === 'hostServer' && (!p.host?.server || p.host.server !== ice.server))
    return msg('Only on ice protecting the same server as the host.')
  if (b.target === 'trojan' && !g.rig.some(q => q.host === ice && hasPrintedType(q, 'trojan')))
    return msg('Requires a trojan on this ice.')
}

// Check the card's own target before blaming an external lock. Strength
// and payment are separate so a plan can still quote the required boosts.
export function breakTargetReason(g: Game, p: Piece, target: Interface | BreakCheck, phase = 'encounter-ice') {
  return needIce(g, phase)
    ?? (typeof target === 'function' ? target(g, p) : interfaceReason(g, p, g.run!.ice!, target))
    ?? breakRestriction(g, p)
}

// Use the printed interfaces even while a card is blank. Keep the replay
// label independent of the detail that distinguishes two button captions.
export function interfaceTerms(p: Piece, type: string, effect: Message, cost?: Message) {
  const { breaker, alternateBreak } = registry[p.id]
  if (alternateBreak && breaker && alternateBreak.type !== breaker.type)
    return { effect, cost, detail: msg(catalogKey(type)) }
  return { effect, cost }
}

export function breakLabel(count: number) {
  return count === 1 ? msg('Break {0}', 1) : count >= 999 ? msg('Break any number') : msg('Break up to {0}', count)
}

// Interrupt 0 lasts for the run. Midway Station Grid checks the server
// and the source each time an ability is used.
export function breakSurcharge(g: Game, p: Piece) {
  return (hasPrintedType(p, 'icebreaker') ? g.run?.flags.breakTax ?? 0 : 0) + g.mod('breakFee', p)
}

// Older offers let the priority window charge Interrupt 0 separately.
export const customBreakFee = (g: Game, p: Piece) => g.quotesBreakFees ? breakSurcharge(g, p) : 0

export function printedBreak(g: Game, p: Piece, b: Breaker, phase: string) {
  if (b.breaks === 0) return // Card-owned modes supply their own costs and requirements.
  const ice = phase === 'encounter-ice' ? g.run?.ice : undefined
  // A dynamic price can depend on ice the Runner hasn't seen.
  const count = b.breaks
  const price = ice || typeof b.breakCost === 'number' ? Math.max(0, breakerValue(g, p, ice, b.breakCost)) + breakSurcharge(g, p) : undefined
  const targetReason = breakTargetReason(g, p, b, phase)
  const reason = targetReason ?? needStrength(g, p) ?? needPayment(g, 'runner', price!, 'ability', p)
  const fixedBatch = g.cardPoolVersion >= 6 && !!b.fixedBatch && count > 1
  const terms = interfaceTerms(p, b.type, fixedBatch ? msg('Break {0}', count) : breakLabel(count), price === undefined ? undefined : msg('{0}₡', price))
  return { count, price, terms, reason, targetReason, fixedBatch }
}

// Ice abilities belong to the Corp. Restrictions on Runner cards don't
// apply, and a click price doesn't determine the number of subroutines.
function iceBreakTarget(g: Game, ice: Piece) {
  if (g.run!.ice !== ice) return msg('Only while encountering this ice.')
  if (!g.run!.subs.some(s => !s.broken && !s.fired)) return msg('No subroutines left to break.')
  return iceAbilityLock(g, ice) ?? iceBreakRestriction(g, def(ice).iceBreakRestriction) ?? breakRestriction(g, ice, 1)
}

function iceBreakCost(g: Game, cost: number) {
  return cost >= 0 ? needPayment(g, 'runner', cost) : needClicks(-cost, g.runner.clicks)
}

export function iceBreakReason(g: Game, ice: Piece, cost: number) {
  return iceBreakTarget(g, ice) ?? iceBreakCost(g, cost)
}

export function printedIceBreak(g: Game, p: Piece, d: Definition, phase: string) {
  const price = d.iceBreakCost
  if (price === undefined) return
  const count = d.iceBreakCount ?? 1
  const targetReason = needIce(g, phase) ?? iceBreakTarget(g, p)
  const reason = targetReason ?? iceBreakCost(g, price)
  const terms = { effect: breakLabel(count), cost: price < 0 ? clickAmount(-price) : msg('{0}₡', price) }
  return { count, price, terms, reason, targetReason }
}

export function outsideBoost(g: Game, p: Piece) {
  const retained = !!g.run && !!(def(p).breaker?.pumpRun || g.run.flags['pumpRun:' + p.uid] || (!g.flags.boostGranted && g.mod('firstBoostLasts')) || g.mod('retainBoost', p))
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
  const reason = paidTiming(phase) ?? (programLocked(g, p) ? msg('Cannot use this program during this run.') : undefined) ?? (b.target === 'chosenServer' && !canUseChosenServer(g, p)
    ? msg('Only on the chosen server.') : needPayment(g, 'runner', price, 'ability', p))
  const offer = { effect: msg('+{0} strength', amount), cost: msg('{0}₡', price) }
  const terms = duration ? withDuration(offer, duration) : pumpTerms(offer)(g, p, phase)
  return { amount, price, terms, reason }
}

// A duration longer than this run is unchanged, but the increase still
// uses the first opportunity, including outside a run (CR 9.10.4).
export function firstBreakerIncrease(g: Game, p: Piece) {
  if (g.flags.boostGranted || !g.mod('firstBoostLasts') || !g.subtype(p, 'icebreaker')) return
  g.flags.boostGranted = 1
  if (g.run) g.run.flags['pumpRun:' + p.uid] = 1
}
