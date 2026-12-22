import { declaresRule } from '../reboot.ts'
import { viruses } from './purge.ts'
import type { Interruption } from './interruption.ts'
import { abilityFlow, mechanic } from './effects.ts'
import type { Match } from './match.ts'
import { InvalidBreak } from './errors.ts'
import { abilityOffer, type ActionTerms, type OfferLabel } from './actionTerms.ts'
import { counterStrength, type PumpCounter } from './gameplayMessages.ts'
import { counter, counterBalance } from './logMessages.ts'
import { appendLabel, cardName, english, joinMessages, labeled, msg, named, type Message } from './messages.ts'
import type { BreakPlan, BreakQuote, CardAction, UnavailableAction } from '../types.ts'
import { canBreak } from './breakPlan.ts'
import { nativeBreakers } from './native.ts'
import { authorizedBatch, nativeAvailable, nativeOffer, planBreak } from './nativeBreakers.ts'
import type { Definition, Effect, Flow, Game, Option, Piece, Run } from './api.ts'
import { choiceValue } from './api.ts'
import { activated, needEncounter } from './activated.ts'
import {
  breakLabel, breakRestriction, breakTargetReason, iceBreakReason, type BreakCheck,
  outsideBoost, printedBreak, printedIceBreak, printedPump, withDuration,
} from './breakRequirements.ts'
import { action, def, priced, programLocked } from './pieces.ts'

// Rank the private menu without deleting a legal activation.
export function rankPumps(g: Game, all: Option[], encounter: boolean) {
  for (const o of all) {
    if (o.dynamic !== 'pump') continue
    const p = g.rig.find((t) => t.uid === o.card)
    if (!p) continue
    const ice = encounter ? g.run?.ice : undefined
    if (def(p).pumpBenefit?.(g, p, ice)) continue
    if (!ice || g.strength(p) >= g.strength(ice) || !canPumpToBreak(g, p)) o.secondary = true
  }
}

export function canPumpToBreak(g: Game, p: Piece) {
  const ice = g.run!.ice!
  const d = def(p)
  if (d.pumpTarget) return d.pumpTarget(g, p, ice) && !breakRestriction(g, p)
  const b = alternateInterface(g, p, ice, d) ?? d.breaker
  return !!b && !breakTargetReason(g, p, b)
}

export function boostWithCounter(g: Game, p: Piece, type: PumpCounter) {
  if (p.zone === 'discard' || !p.counters[type]) return
  const left = --p.counters[type]
  const entry = g.logBoard({ kind: 'counter', uid: p.uid, counter: type, amount: -1 }, counterBalance(p, type, -1, left), p)
  g.boost(p, counterStrength, entry)
}

function* boostStrength(g: Game, p: Piece, fee: number, amount: number): Flow {
  const cost = g.fund('runner', fee, { purpose: 'ability', target: p, reason: { strength: amount } })
  return yield* breaker.resolve({ kind: 'pump', g, p, amount }, cost)
}

function pumpOption(g: Game, p: Piece, { terms, price, amount }: NonNullable<ReturnType<typeof printedPump>>): Option {
  const parts = [terms.effect, terms.cost!]
  if (terms.detail) parts.push(terms.detail)
  return {
    ...action('ability', joinMessages(parts), p, () => boostStrength(g, p, price, amount)),
    dynamic: 'pump', terms, creditCost: price,
  }
}

export function outsidePumps(g: Game, offer: 'all' | 'retained' | 'expiring') {
  const options: Option[] = []
  for (const p of g.rig) {
    if (programLocked(g, p)) continue
    const d = def(p)
    if (!d.breaker) continue
    const { retained, duration } = outsideBoost(g, p)
    if (offer !== 'all' && offer !== (retained ? 'retained' : 'expiring')) continue
    const pump = printedPump(g, p, d.breaker, 'outside-pump', duration)
    if (pump && !pump.reason) options.push(pumpOption(g, p, pump))
    for (const a of d.abilities?.(g, p, 'runner', 'outside-pump') ?? []) {
      if (a.dynamic !== 'pump') continue
      options.push({
        id: p.id, card: p.uid, ...a, ...labeled(joinMessages([a.labelMessage, duration])),
        terms: withDuration(a.terms ?? { effect: a.labelMessage }, duration),
      })
    }
  }
  return options
}

export { InvalidBreak }

// Validate before starting a paid activation. The wire carries no prices.
// Keep our own copy of the targets across optional reactions and payments.
export function plannedBreak(option: Option, plan: BreakPlan) {
  const { breakSelected, breakQuote } = option
  if (
    !breakQuote || !breakSelected || plan?.ice !== breakQuote.ice ||
    !Array.isArray(plan.subs) || !canBreak(breakQuote, plan.subs, false, true)
  )
    throw new InvalidBreak('Invalid subroutine selection')
  const subs = plan.subs.slice()
  return () => breakSelected(subs)
}

// A quote augments a legal paid ability without introducing another menu key.
// Some ice limits only its printed subroutines, not ones granted by effects.
function quote(
  g: Game, p: Piece, affordable: number, boost: number, price: number, per: number, clicks?: number,
): BreakQuote {
  const r = g.run!, ice = r.ice!
  const limit = g.printedLeft(ice, p)
  if (nativeBreakers) return nativeOffer(ice.uid, r.subs, limit, g.breakLimit(ice, p), affordable, boost, price, per, clicks)
  const eligible: number[] = []
  const native: number[] = []
  r.subs.forEach((s, i) => {
    if (s.broken || s.fired || (s.native && !limit)) return
    eligible.push(i)
    if (s.native) native.push(i)
  })
  return {
    ice: ice.uid, eligible, boost, price, per,
    ...(clicks ? { clicks } : {}),
    max: Math.min(eligible.length, g.breakLimit(ice, p), affordable * per),
    ...(native.length > limit ? { native, nativeLimit: limit } : {}),
  }
}

// Hold references so an inserted or removed subroutine cannot redirect a
// previously authorized activation. Never substitute a different target.
function available(g: Game, p: Piece, ice: Piece, selected: Run['subs']) {
  const r = g.run
  if (!r || r.ended || r.flags.redirected || r.flags.bypass || r.ice !== ice ||
      !ice.rezzed || !ice.installedOrEncountered) return false
  if (nativeBreakers) return nativeAvailable(r.subs, selected, g.printedLeft(ice, p), g.breakLimit(ice, p))
  return selected.every((s) => !s.broken && !s.fired && r.subs.includes(s)) &&
    selected.length <= g.breakLimit(ice, p) &&
    selected.filter((s) => s.native).length <= g.printedLeft(ice, p)
}

// These costs are paid after the per-subroutine credits and their reactions.
// Keep the obligation itself, never the ability callback, through that payment.
export type PerSubCost = 'power' | 'once-per-run' | 'flip-copy'
type Activation = { g: Game; p: Piece; ice: Piece; per: number; batch?: Run['subs']; price: number }

// The activated ability owns the payment, the quoted strength changes
// and the exact subroutines authorized by the Runner. Each reaction must
// settle before any unused targets can be checked for a new activation.
type BreakProgress =
  | { kind: 'pump'; g: Game; p: Piece; amount: number }
  | (Activation & { kind: 'single'; cost?: PerSubCost; fee?: number; fixedBatch?: true })
  | (IceBreak & { kind: 'ice'; payment?: { batch?: Run['subs']; action?: CardAction } })
  | (PlannedBreak & { kind: 'plan'; payment?: 'pump' | 'break' })

// A payment always belongs to the activated breaker until it has been
// debited and its reactions have finished. Only the last break in a plan
// can pass directly to a target selection, on-break ability or reaction.
export function checkBreakerActivation(child: Interruption, origin: 'pump' | 'stealth' | 'break' | 'planned-break') {
  const { source, mechanic, selection } = child
  if (origin === 'stealth') {
    if (!source || mechanic !== 'stealth-boost') return false
    const { change, target } = selection as { change: number; target: Piece }
    return change < 0 ? target.card.type === 'ice' : target === source
  }
  if (mechanic === 'breaker') {
    const cost = selection as BreakProgress
    // Ice can supply its own break ability without being a Runner source.
    if (cost.kind === 'ice') return !source && (origin === 'break' || origin === 'planned-break')
    if (cost.p !== source) return false
    if (cost.kind === 'pump') return origin === 'pump'
    return cost.kind === 'plan' ? origin === 'planned-break' : origin === 'break' || origin === 'planned-break'
  }
  const printedRule = !!source && !!child.card && declaresRule(source.id, child.card)
  if (source && selection.p === source && (
    mechanic === 'boost-and-break' || child.choice === 'boost-and-break-amount' ||
    origin === 'pump' && (mechanic === 'mixed-stealth-boost' || child.choice === 'mixed-boost-amount') ||
    def(source).stealthCost && printedRule && !def(source).tracksStealth))
    return true
  // A combined ability starts as a pump when below strength. Once paid,
  // its row choices and reactions belong directly to that same activation.
  if (origin === 'pump' && !(source && def(source).breaker?.boostAndBreak))
    return !!source && (!!child.card || child.ownChoice) && child.ability
  if (source && def(source).tracksStealth && printedRule && selection.p === source)
    return Reflect.get(selection, 'pump') === false
  if (mechanic === 'break-tax') return !!source && selection.p === source
  if (source && def(source).onlyEndSub && (printedRule || child.ownChoice)) return selection.p === source
  if (child.event === 'break') return true
  if (child.choice !== 'break-subroutine' && mechanic !== 'subroutine-break' && mechanic !== 'protect-subroutine') return false
  return source ? selection.p === source : selection.p?.card.type === 'ice'
}

const breaker = mechanic('breaker', function* (state: BreakProgress): Flow {
  switch (state.kind) {
    case 'pump': return state.g.boost(state.p, state.amount)
    case 'single': {
      const { g, p, ice, per, batch, price, cost } = state
      if (state.fee) {
        const { fee, ...progress } = state
        if (g.money('runner', 'ability', p) < fee) return
        return yield* breaker.resolve({ ...progress, price: fee },
          g.fund('runner', fee, { purpose: 'ability', target: p, receipt: 'included' }))
      }
      switch (cost) {
        case 'once-per-run': g.run!.flags[p.uid] = 1; break
        case 'power':
          g.spendBreakCounter(p, 'power')
          break
        case 'flip-copy': g.turnFace(g.hosted(p).find(t => t.id === p.id && t.faceup)!, false); break
      }
      if (!batch || available(g, p, ice, batch)) {
        // CR 1.15.2e. A paid X selects X distinct subroutines if possible.
        const exact = !!state.fixedBatch || (g.cardPoolVersion >= 6 && !!cost)
        return yield* g.breakSubs(p, per, batch ?? (exact ? 'exact' : undefined), price)
      }
      return
    }
    case 'ice': {
      const { kind, payment, ...data } = state
      if (!payment) return yield* useIce(data)
      const { g, ice, per, pending } = data
      const { batch } = payment
      if (batch && !available(g, ice, ice, batch)) {
        if (pending?.length) return yield* useIce(data)
        return
      }
      const breaking = g.breakSubs(ice, per, batch, undefined, payment.action)
      if (pending?.length) return yield* breaker.resolve({ ...data, kind }, breaking)
      return yield* breaking
    }
    case 'plan': {
      const { kind, payment, ...data } = state
      const { g, p, ice, pending, breaks, breakCost } = data
      if (!payment) return yield* plannedActivation(data)
      if (payment === 'pump') {
        g.boost(p, data.pump)
        return yield* plannedBoost(data)
      }
      if (!available(g, p, ice, pending)) return
      const breaking = g.breakSubs(p, breaks, pending.splice(0, breaks), breakCost)
      if (pending.length) return yield* breaker.resolve({ ...data, kind }, breaking)
      return yield* breaking
    }
  }
}, (child, state) => {
  const breaking = child.mechanic === 'protect-subroutine' || child.mechanic === 'subroutine-break' || child.choice === 'break-subroutine' || child.event === 'break'
  switch (state.kind) {
    case 'pump': return child.pays('runner', state.p, undefined, 'ability')
    case 'single':
      if (!state.price && state.p === state.ice && child.choice === 'grip')
        return child.selection.p === state.ice && child.position.choice.card === state.ice.id
      if (!state.price && child.choice === 'spend-virus-counter')
        return child.selection.p === state.p && Reflect.get(child.selection, 'breaking') === true
      if (!state.price && child.choice === 'grip-card' && child.position.choice.card && declaresRule(state.p.id, child.position.choice.card))
        return child.selection.p === state.p && Reflect.get(child.selection, 'boost') === false
      return state.price ? child.pays('runner', state.p, state.price, 'ability') : child.trash || child.paying
    case 'ice':
      if (!state.payment) return !!state.pending?.length && breaking
      return state.self < 0 ? child.event === 'iceBreakClick' : child.pays('runner', undefined, state.self)
    case 'plan':
      if (state.id !== state.p.id || !state.pending.length || new Set(state.pending).size !== state.pending.length) return false
      // A repeated counter break still owes its current batch while
      // the Runner chooses a virus or a credit source for a surcharge.
      if (!state.payment && child.mechanic === 'breaker') {
        const cost = child.selection as BreakProgress
        return def(state.p).counterBreak?.amount === state.breaks && cost.kind === 'single' && !cost.cost &&
          cost.p === state.p && cost.ice === state.ice && cost.per === state.breaks &&
          (!state.g.quotesBreakFees || cost.price + (cost.fee ?? 0) === state.breakCost) &&
          cost.batch?.length === state.breaks && new Set(cost.batch).size === state.breaks &&
          cost.batch.every(s => !state.pending.includes(s))
      }
      if (!state.payment) return breaking
      return child.pays('runner', state.p, state.payment === 'pump' ? state.pumpCost : state.breakCost, 'ability')
  }
})

// The caller has checked the card's requirements. Both paths use its normal
// payment, including trash effects and delayed abilities, exactly once.
export function singleBreak(
  g: Game, p: Piece, per: number, otherCost: Message, pay: Effect | PerSubCost,
  fixedBatch = false, fee = g.mod('breakFee', p), stealthPrice = 0,
): Pick<Option, 'exec' | 'breakCount' | 'breakQuote' | 'breakSelected'> {
  const r = g.run!, ice = r.ice!
  const perSub = typeof pay === 'string'
  const use = function* (subs?: number[]): Flow {
    const batch = subs?.map((i) => r.subs[i])
    if (perSub) {
      const cost = g.fund('runner', per + fee, { purpose: 'ability', target: p, receipt: 'included' })
      return yield* breaker.resolve({ kind: 'single', g, p, ice, per, batch, price: per + fee, cost: pay }, cost)
    }
    return yield* breaker.resolve({ kind: 'single', g, p, ice, per, batch, price: 0, ...(fixedBatch && { fixedBatch: true }), ...(fee ? { fee } : {}) }, pay(g, p))
  }
  const breakQuote = quote(g, p, 1, 0, fee + (perSub ? per : stealthPrice), per)
  if (perSub) breakQuote.exact = per
  if (fixedBatch) breakQuote.fixedBatch = true
  breakQuote.otherCostMessage = perSub || fee ? msg('{0}₡ + {1}', breakQuote.price, otherCost) : otherCost
  breakQuote.otherCost = english(breakQuote.otherCostMessage)
  return { exec: use, breakCount: per, breakSelected: use, breakQuote }
}

export function toolBreak(
  label: OfferLabel, per: number, cost: Message, pay: Effect, checks: { target?: BreakCheck; cost?: BreakCheck },
): NonNullable<Definition['abilities']> {
  const offer = abilityOffer(label, 0)
  const terms = offer.terms ?? { effect: breakLabel(per), cost }
  const target: BreakCheck = (g, p) => needEncounter(g) ?? checks.target?.(g, p)
  return activated({
    side: 'runner', kind: 'break', terms,
    need: (g, p, _side, phase) => breakTargetReason(g, p, target, phase),
    breakCost: checks.cost,
  }, (g, p) => [{ kind: 'ability', ...offer, terms, ...singleBreak(g, p, per, cost, pay) }])
}

// Printed modes only. Full-break shortcuts must never suggest an
// unavailable sequence of plays.
export function blockedBreaks(g: Game, p: Piece, phase: string, d = def(p), waiting?: Message): UnavailableAction[] {
  const out: UnavailableAction[] = []
  function add(kind: 'break' | 'pump', printed?: { terms: ActionTerms; reason?: Message }, encounterBreak?: string) {
    if (!printed) return
    const reason = printed.reason ?? waiting
    if (reason) out.push({ kind, terms: printed.terms, reason, ...(encounterBreak && { encounterBreak }) })
  }
  const own = printedIceBreak(g, p, d, phase)
  if (own) add('break', own, !waiting && !own.targetReason ? p.uid : undefined)
  if (d.breaker) {
    if (!d.counterBreak) {
      const b = d.breaker
      const printed = printedBreak(g, p, b, phase)
      // A fixed ceiling or exact strength is also a target requirement.
      // Ignore just that test for display, retaining subtype, locks and limits.
      const strengthTarget = b.target === 'zero' || b.target === 'equal'
      const ice = phase === 'encounter-ice' && !waiting && printed?.reason && g.run?.ice
      const matches = ice && (!printed.targetReason || strengthTarget && !breakTargetReason(g, p, { type: b.type }, phase))
      add('break', printed, matches ? ice.uid : undefined)
    }
    add('pump', printedPump(g, p, d.breaker, phase))
  }
  return out
}

type IceBreak = { g: Match; ice: Piece; self: number; per: number; pending?: Run['subs'] }

function* useIce(data: IceBreak): Flow {
  const { g, ice, self, per, pending } = data
  if (pending && (!pending.length || !available(g, ice, ice, pending) || def(ice).iceBreakCost !== self ||
      (def(ice).iceBreakCount ?? 1) !== per || iceBreakReason(g, ice, self))) return
  const batch = pending?.splice(0, per)
  // Only the payment is controlled by the Corp. Carry its activation
  // into the Runner's break even across funding or target selection.
  const source = g.resources.ability(ice)
  if (self < 0) {
    g.changeClicks('runner', self, ice, 'included')
    if (g.run && (g.activeCards('corp').some(p => def(p).remembersClickBreak) || g.deckIncludes('corp', d => !!d.remembersClickBreak))) g.run.flags.clickBreak = 1
  }
  const cost = self < 0
    ? g.emit('iceBreakClick', ice)
    : abilityFlow({ g, side: 'corp', source }, () => g.fund('runner', self, { receipt: 'included' }))
  return yield* breaker.resolve({ ...data, kind: 'ice', payment: { batch, action: source.action } }, cost)
}

// Resolve only the quoted activations, one at a time. A reaction can change
// strength, prices, the abilities in play or even the subroutines themselves.
type PlannedBreak = {
  g: Match; p: Piece; ice: Piece; id: string; pending: Run['subs']
  pump: number; pumpCost: number; times: number; breaks: number; breakCost: number
  alternate?: true
}

function alternateInterface(g: Game, p: Piece, ice: Piece, { breaker, alternateBreak }: Definition) {
  // Against ice with both subtypes Savant can still break a single sentry
  // row manually. Its automatic plan should use the equally priced pair.
  if (g.cardPoolVersion >= 6 && breaker?.fixedBatch && g.subtype(ice, breaker.type)) return
  if (breaker && alternateBreak && g.subtype(ice, alternateBreak.type) && alternateBreak.enabled(g, p))
    return { ...breaker, type: alternateBreak.type, breaks: 1, breakCost: alternateBreak.cost }
}

// These repeatable alternatives are free or cover ice the ordinary
// interface cannot break. Mixed costs and limited uses stay manual.
export function quickInterface(g: Game, p: Piece, ice: Piece) {
  const d = def(p)
  return alternateInterface(g, p, ice, d) ?? d.breaker
}

function usable({ g, p, ice, pending, id, alternate }: PlannedBreak) {
  // Keep the selected ability across payments and reactions. Never
  // switch to a paid batch when a free break stops being legal.
  const d = def(p)
  const b = alternate ? alternateInterface(g, p, ice, d) : d.breaker
  if (b && p.id === id && p.zone === 'installed' && p.faceup && available(g, p, ice, pending) &&
      !breakTargetReason(g, p, b))
    return b
}

// The selected option already owns the first activation. Every
// continuation, including one reopened from a save, starts the next.
function* plannedBoost(data: PlannedBreak, first = false): Flow {
  const { g, p, ice, pump, pumpCost, times } = data
  if (!times || g.strength(p) >= g.strength(ice)) return yield* plannedActivation(data, first)
  const b = usable(data)
  const current = b && printedPump(g, p, b, 'encounter-ice')
  if (!current || current.reason || !authorizedBatch({ quotedCount: pump, quotedPrice: pumpCost,
    count: current.amount, price: current.price, pending: data.pending.length })) return
  data.times--
  if (!first) g.resources.repeatActivation(p)
  const payment = g.fund('runner', pumpCost, { purpose: 'ability', target: p, reason: { strength: pump } })
  return yield* breaker.resolve({ ...data, kind: 'plan', payment: 'pump' }, payment)
}

function* plannedActivation(data: PlannedBreak, first = false): Flow {
  const { g, p, ice, breaks, breakCost, pending } = data
  const rule = def(p).counterBreak
  if (rule) {
    // Regenerate the printed activation after every payment or break. Do
    // not fall back to trashing the card if the next counter is gone.
    if (p.id !== data.id || p.zone !== 'installed' || !p.faceup || !available(g, p, ice, pending)) return
    const option = def(p).abilities?.(g, p, 'runner', 'encounter-ice')
      .find(o => o.breakCount && o.abilityMode === rule.mode)
    if (!option?.breakSelected) return
    const count = authorizedBatch({ quotedCount: breaks, quotedPrice: breakCost, pending: pending.length,
      count: option.breakCount, counter: rule.amount, price: option.breakQuote?.price,
      taxed: g.quotesBreakFees ? !!g.run!.flags.breakTax && g.subtype(p, 'icebreaker') : undefined })
    if (!count) return
    const selected = pending.splice(0, count).map(s => g.run!.subs.indexOf(s))
    if (!first) g.resources.repeatActivation(p)
    const breaking = option.breakSelected(selected)
    if (pending.length) return yield* breaker.resolve({ ...data, kind: 'plan' }, breaking)
    return yield* breaking
  }
  const b = usable(data)
  const current = b && printedBreak(g, p, b, 'encounter-ice')
  if (!current || current.reason || !authorizedBatch({ quotedCount: breaks, quotedPrice: breakCost,
    count: current.count, price: current.price, pending: pending.length })) return
  if (!first) g.resources.repeatActivation(p)
  const cost = g.fund('runner', breakCost, { purpose: 'ability', target: p, receipt: 'included' })
  return yield* breaker.resolve({ ...data, kind: 'plan', payment: 'break' }, cost)
}

const customBreakTax = mechanic('break-tax', function* ({ g, p, position }: { g: Game; p: Piece; position: number; tax: number }): Flow {
  const action = def(p).abilities?.(g, p, 'runner', 'encounter-ice').filter(o => o.breakCount)[position]
  if (action?.exec) yield* action.exec()
}, (child, { p, tax }) => child.pays('runner', p, tax, 'ability'))

// An interface with a non-credit cost still pays any additional fee.
export function taxedInterface(g: Game, p: Piece, option: Option, position: number) {
  const tax = g.run?.flags.breakTax
  if (!tax || !g.subtype(p, 'icebreaker')) return true
  const total = tax + (option.creditCost ?? (g.quotesBreakFees ? option.breakQuote?.price : undefined) ?? 0)
  if (g.money('runner', 'ability', p) < total) return false
  option.creditCost = total
  if (g.quotesBreakFees && option.labelMessage) appendLabel(option, msg('{0}₡', tax), ' + ')
  if (option.terms) option.terms = { ...option.terms, cost: option.terms.cost
    ? joinMessages([option.terms.cost, msg('{0}₡', tax)], ' + ') : msg('{0}₡', tax) }
  option.breakQuote = undefined
  option.breakSelected = undefined
  option.exec = () => customBreakTax.resolve({ g, p, position, tax }, g.fund('runner', tax, { purpose: 'ability', target: p }))
  return true
}

export function breakers(g: Match, abilities: Option[] = []): Option[] {
  const r = g.run!,
    ice = r.ice!,
    money = g.money('runner')
  const opts: Option[] = []
  const left = r.subs.filter((s) => !s.broken && !s.fired).length
  const ability = printedIceBreak(g, ice, def(ice), 'encounter-ice')
  if (ability && !ability.reason) {
    const { count: per, price: self, terms } = ability
    // Preserve the canonical replay label. The button uses the click icon.
    const price = self >= 0 ? terms.cost : named(self === -1 ? '{n} click' : '{n} clicks', { n: -self })
    const afford = self < 0 ? Math.floor(g.runner.clicks / -self) : self ? Math.floor(money / self) : left
    opts.push({
      ...action('runner-ability',
        joinMessages([terms.effect, price]),
        ice, () => useIce({ g, ice, self, per })),
      terms, breakCount: per,
      creditCost: self >= 0 ? self : undefined,
      breakQuote: quote(g, ice, afford, 0, Math.max(0, self), per, Math.max(0, -self)),
      breakSelected: subs => useIce({ g, ice, self, per, pending: subs.map(i => r.subs[i]) }),
    })
  }
  for (const p of g.rig) {
    if (programLocked(g, p)) continue
    if (!p.faceup) continue
    const d = def(p)
    const { breaker: standard, counterBreak: rule } = d
    const alternate = alternateInterface(g, p, ice, d)
    const b = alternate ?? standard
    if (!b && !rule) continue
    if (r.flags.breakTax && rule) {
      const pump = b && printedPump(g, p, b, 'encounter-ice')
      if (pump && !pump.reason) opts.push(pumpOption(g, p, pump))
      continue
    }
    const special = rule ?? (alternate && d.alternateBreak)
    const manual = special && abilities.find(o => o.card === p.uid && o.breakCount && o.abilityMode === special.mode)
    const money = g.money('runner', 'ability', p)
    const ordinary = standard && !rule ? printedBreak(g, p, standard, 'encounter-ice') : undefined
    const preferred = alternate ? printedBreak(g, p, alternate, 'encounter-ice') : ordinary
    const boost = b && printedPump(g, p, b, 'encounter-ice')
    const pump = boost?.amount ?? 0, pumpCost = boost?.price ?? 0
    const breaks = rule?.amount ?? preferred?.count ?? 0
    const counterFee = rule && g.quotesBreakFees ? g.mod('breakFee', p) : 0
    const breakCost = preferred?.price ?? counterFee
    // A legal manual interface already met any strength or hosting test.
    const diff = manual ? 0 : g.strength(ice) - g.strength(p)
    // Strength-plus-counter and grip shortcuts can't quote a third
    // payment. Offer the boost separately, then price each counter batch.
    if (counterFee && diff > 0) {
      if (boost && !boost.reason) opts.push(pumpOption(g, p, boost))
      continue
    }
    const counters = rule && (rule.counter === 'virus' ? viruses(g, p) : p.counters[rule.counter] ?? 0)
    const grip = rule && diff > 0 && counters && counters >= rule.cost
      ? abilities.find(o => o.card === p.uid && o.gripPump) : undefined
    // Only an offered counter pump on this exact copy can supply strength.
    const token = diff > 0 && !pump ? abilities.find(o => o.card === p.uid && o.message?.kind === 'counterPump') : undefined
    const type = token?.message?.kind === 'counterPump' ? token.message.type : undefined
    const max = g.breakLimit(ice, p)
    const canTarget = rule
      ? breaks > 0 && (!!manual || (diff > 0 && b && !breakTargetReason(g, p, b)))
      : preferred && !preferred.targetReason
    const offers = planBreak({ diff, left, max, money, pump, pumpCost, breaks, breakCost, canTarget: !!canTarget,
      counterCost: rule?.cost, counters, boostStrength: type && counterStrength, boostBalance: type && p.counters[type],
      gripPump: grip && canPumpToBreak(g, p) ? grip.gripPump : undefined, hand: g.runner.hand.length })
    // Trashing grip cards may trigger reactions before the counter activation.
    if (rule && grip && offers.grip) {
      const { cards, charges } = offers.grip
      const cost = quote(g, p, charges, 0, 0, breaks)
      if (cost.max) grip.gripBreak = { ...cost, cards, breakCounter: { type: rule.counter, count: rule.cost } }
    }
    let hasFull = false
    let selective: Pick<Option, 'breakQuote' | 'breakSelected' | 'breakMode'> | undefined
    if (offers.quick) {
      const { times, spend, affordable, boostCounters, total } = offers.quick
      const counterBoost = type && boostCounters ? { type, count: boostCounters } : undefined
      const quick = function* (subs?: number[]): Flow {
        const pending = subs?.map((i) => r.subs[i]) ?? r.subs.filter((s) => !s.fired && !s.broken)
        const plan: PlannedBreak = { g, p, ice, pending, id: p.id, times, pump, pumpCost, breaks, breakCost }
        if (alternate) plan.alternate = true
        if (counterBoost) {
          // Counter pumps settle synchronously. Use the same activation as
          // a manual boost before entering the interruptible credit payments.
          if (!usable(plan) || p.counters[counterBoost.type] < counterBoost.count) return
          for (let i = 0; i < counterBoost.count && g.strength(p) < g.strength(ice); i++) {
            if (i) g.resources.repeatActivation(p)
            boostWithCounter(g, p, counterBoost.type)
          }
        }
        return yield* plannedBoost(plan, !counterBoost)
      }
      const breakQuote = quote(g, p, affordable, spend, breakCost, breaks)
      if (preferred?.fixedBatch) breakQuote.fixedBatch = true
      if (counterBoost) breakQuote.counterBoost = counterBoost
      if (rule) breakQuote.breakCounter = { type: rule.counter, count: rule.cost }
      selective = { breakSelected: quick, breakQuote }
      if (special?.mode) selective.breakMode = special.mode
      if (token) Object.assign(token, selective)
      if (manual) {
        Object.assign(manual, selective)
        if (counterFee) manual.creditCost = counterFee
      }
      if (total !== undefined) {
        const full = action('dynamic-ability', msg('Fully break {0}', cardName(ice)), p, quick)
        full.dynamic = 'auto-pump-and-break'
        if (special?.mode) full.breakMode = special.mode
        if (spend) full.boostCredits = spend
        if (!rule || total) priced(full, total)
        else full.creditCost = 0
        if (rule) {
          const count = Math.ceil(left / breaks) * rule.cost
          full.breakCounter = { type: rule.counter, count }
          appendLabel(full, counter(count, rule.counter), total ? ' + ' : ' · ')
        }
        if (counterBoost) {
          full.counterBoost = counterBoost
          appendLabel(full, counter(counterBoost.count, counterBoost.type), ' + ')
        }
        hasFull = true
        if (manual) manual.fullBreakActivation = true
        opts.push(full)
      }
    }
    // Only the preferred interface gets the multi-activation quote.
    // The ordinary printed batch has its own cost and eligibility.
    if (ordinary && !ordinary.reason) {
      const { count: per, terms } = ordinary, price = ordinary.price!
      opts.push({
        ...priced(action('ability', terms.effect, p, function* () {
          const cost = g.fund('runner', price, { purpose: 'ability', target: p, receipt: 'included' })
          return yield* breaker.resolve({ kind: 'single', g, p, ice, per, price, ...(ordinary.fixedBatch && { fixedBatch: true }) }, cost)
        }), price),
        ...(!alternate && selective),
        ...(!alternate && hasFull && { fullBreakActivation: true as const }),
        terms, breakCount: per, secondary: left === 1 && left <= max, [choiceValue]: 'break',
      })
    }
    if (boost && !boost.reason) opts.push({ ...pumpOption(g, p, boost), ...(diff > 0 && selective) })
  }
  return opts
}
