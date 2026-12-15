import type { Interruption } from './interruption.ts'
import { mechanic } from './effects.ts'
import type { Match } from './match.ts'
import { InvalidBreak } from './errors.ts'
import { abilityOffer, clickAmount, type OfferLabel } from './actionTerms.ts'
import { counterStrength, type PumpCounter } from './gameplayMessages.ts'
import { counter } from './logMessages.ts'
import { appendLabel, cardName, english, joinMessages, labeled, msg, named, type Message } from './messages.ts'
import type { BreakPlan, BreakQuote, UnavailableAction } from '../types.ts'
import { canBreak } from './breakPlan.ts'
import type { Definition, Effect, Flow, Game, Option, Piece, Run, Value } from './api.ts'
import { choiceValue } from './api.ts'
import { activated, needEncounter } from './activated.ts'
import { breakRestriction, needIce, needIceType, needStrength, noBreak } from './breakRequirements.ts'
import { needClicks, needCredits, paidTiming } from './requirements.ts'
import { action, def, priced } from './pieces.ts'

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
  const r = g.run!
  const ice = r.ice!
  if (
    !r.subs.some((s) => !s.broken && !s.fired) ||
    g.run?.flags['noBreak' + p.uid] ||
    g.mod('preventBreak', ice) ||
    !g.breakLimit(ice, p)
  )
    return false
  const d = def(p)
  if (d.pumpTarget) return d.pumpTarget(g, p, ice)
  const b = alternateInterface(g, p, ice, d) ?? d.breaker
  return (
    !!b &&
    (b.type === 'all' || g.subtype(ice, b.type)) &&
    (typeof b.breaks !== 'function' || b.breaks(g, p, ice) > 0)
  )
}

export function boostWithCounter(g: Game, p: Piece, type: PumpCounter) {
  if (p.zone === 'discard' || !p.counters[type]) return
  p.counters[type]--
  g.boost(p, counterStrength)
}

function* boostStrength(g: Game, p: Piece, fee: number, amount: number): Flow {
  const cost = g.fund('runner', fee, { purpose: 'ability', target: p, reason: { strength: amount } })
  return yield* breaker.resolve({ kind: 'pump', g, p, amount }, cost)
}

export function outsidePumps(g: Game, offer: 'all' | 'retained' | 'expiring') {
  const options: Option[] = []
  for (const p of g.rig) {
    const b = def(p).breaker
    if (!b) continue
    const retained = g.run && g.mod('retainBoost', p)
    if (offer !== 'all' && offer !== (retained ? 'retained' : 'expiring')) continue
    const suffix = msg(retained ? 'this run' : 'expires immediately')
    const value = (v: number | Value) => (typeof v === 'number' ? v : v(g, p))
    const pump = value(b.pump)
    const fee = Math.max(0, value(b.pumpCost))
    if (pump > 0 && !needCredits(fee, g.money('runner', 'ability', p))) {
      const effect = msg('+{0} strength', pump)
      const cost = msg('{0}₡', fee)
      options.push({
        dynamic: 'pump',
        creditCost: fee,
        ...action('ability', joinMessages([effect, cost, suffix]), p,
          () => boostStrength(g, p, fee, pump)),
        terms: { effect, cost, detail: suffix },
      })
    }
    for (const a of def(p).abilities?.(g, p, 'runner', 'outside-pump') ?? []) {
      if (a.dynamic !== 'pump') continue
      const terms = a.terms ?? { effect: a.labelMessage }
      options.push({
        id: p.id, card: p.uid, ...a, ...labeled(joinMessages([a.labelMessage, suffix])),
        terms: { ...terms, detail: terms.detail ? joinMessages([terms.detail, suffix]) : suffix },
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
    !Array.isArray(plan.subs) || !canBreak(breakQuote, plan.subs) ||
    plan.subs.some((i, j) => j > 0 && i <= plan.subs[j - 1])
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
  return !!r && !r.ended && !r.flags.redirected && !r.flags.bypass && r.ice === ice &&
    ice.rezzed && ice.zone === 'installed' &&
    selected.every((s) => !s.broken && !s.fired && r.subs.includes(s)) &&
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
  | (Activation & { kind: 'single'; cost?: PerSubCost })
  | (IceBreak & { kind: 'ice'; payment?: { batch?: Run['subs'] } })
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
  if (origin === 'pump')
    return !!source && (!!child.card || child.ownChoice) && child.ability
  if (child.event === 'break') return true
  if (child.choice !== 'break-subroutine' && mechanic !== 'subroutine-break') return false
  return source ? selection.p === source : selection.p?.card.type === 'ice'
}

const breaker = mechanic('breaker', function* (state: BreakProgress): Flow {
  switch (state.kind) {
    case 'pump': return state.g.boost(state.p, state.amount)
    case 'single': {
      const { g, p, ice, per, batch, price, cost } = state
      switch (cost) {
        case 'once-per-run': g.run!.flags[p.uid] = 1; break
        case 'power':
          g.spendBreakCounter(p, 'power')
          break
        case 'flip-copy': g.hosted(p).find(t => t.id === p.id && t.faceup)!.faceup = false; break
      }
      if (!batch || available(g, p, ice, batch)) return yield* g.breakSubs(p, per, batch, price)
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
      const breaking = g.breakSubs(ice, per, batch)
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
  const breaking = child.mechanic === 'subroutine-break' || child.choice === 'break-subroutine' || child.event === 'break'
  switch (state.kind) {
    case 'pump': return child.pays('runner', state.p, undefined, 'ability')
    case 'single':
      return state.price ? child.pays('runner', state.p, state.price, 'ability') : child.trash || child.paying
    case 'ice':
      if (!state.payment) return !!state.pending?.length && breaking
      return state.self < 0 ? child.event === 'iceBreakClick' : child.pays('runner', undefined, state.self)
    case 'plan':
      if (state.id !== state.p.id || !state.pending.length || new Set(state.pending).size !== state.pending.length) return false
      if (!state.payment) return breaking
      return child.pays('runner', state.p, state.payment === 'pump' ? state.pumpCost : state.breakCost, 'ability')
  }
})

// The caller has checked the card's requirements. Both paths use its normal
// payment, including trash effects and delayed abilities, exactly once.
export function singleBreak(
  g: Game, p: Piece, per: number, otherCost: Message, pay: Effect | PerSubCost,
): Pick<Option, 'exec' | 'breakCount' | 'breakQuote' | 'breakSelected'> {
  const r = g.run!, ice = r.ice!
  const perSub = typeof pay === 'string'
  const use = function* (subs?: number[]): Flow {
    const batch = subs?.map((i) => r.subs[i])
    if (perSub) {
      const cost = g.fund('runner', per, { purpose: 'ability', target: p, receipt: 'included' })
      return yield* breaker.resolve({ kind: 'single', g, p, ice, per, batch, price: per, cost: pay }, cost)
    }
    return yield* breaker.resolve({ kind: 'single', g, p, ice, per, batch, price: 0 }, pay(g, p))
  }
  if (r.subs.length < 2) return { exec: use, breakCount: per, breakSelected: use }
  const breakQuote = quote(g, p, 1, 0, perSub ? per : 0, per)
  if (perSub) breakQuote.exact = per
  breakQuote.otherCostMessage = perSub ? msg('{0}₡ + {1}', per, otherCost) : otherCost
  breakQuote.otherCost = english(breakQuote.otherCostMessage)
  return { exec: use, breakCount: per, breakSelected: use, breakQuote }
}

export function toolBreak(
  label: OfferLabel, per: number, cost: string, pay: Effect, need: (g: Game, p: Piece) => Message | undefined,
): NonNullable<Definition['abilities']> {
  const offer = abilityOffer(label, 0)
  return activated({
    side: 'runner', kind: 'break', terms: offer.terms ?? { effect: offer.labelMessage },
    need: (g, p, _side, phase) => needIce(g, phase) ?? needEncounter(g) ?? breakRestriction(g, p)
      ?? (g.mod('nonBreaker', p) ? noBreak() : need(g, p)),
  }, (g, p) => [{ kind: 'ability', ...offer, ...singleBreak(g, p, per, msg(cost), pay) }])
}

function iceBreakReason(g: Game, ice: Piece, cost: number) {
  if (!g.run!.subs.some(s => !s.broken && !s.fired)) return msg('No subroutines left to break.')
  if (iceAbilityBlocked(g, ice) || g.mod('nonBreaker', ice) || g.breakLimit(ice, ice) <= 0) return noBreak()
  return cost >= 0 ? needCredits(cost, g.money('runner')) : needClicks(-cost, g.runner.clicks)
}

function interfaceReason(g: Game, b: NonNullable<Definition['breaker']>, count: number) {
  return needIceType(g, b.type) ?? (count > 0 ? undefined : b.zeroBreaks ?? noBreak())
}

export function breakLabel(count: number) {
  if (!count) return msg('Break')
  return count === 1 ? msg('Break {0}', 1) : count >= 999 ? msg('Break any number') : msg('Break up to {0}', count)
}

// Only describe printed abilities. Full-break shortcuts are conveniences,
// and unavailable shortcuts should not suggest a sequence of plays.
export function blockedBreaks(g: Game, p: Piece, phase: string, d = def(p)): UnavailableAction[] {
  const { breaker: b, iceBreakCost, counterBreak } = d
  const out: UnavailableAction[] = []
  if (iceBreakCost !== undefined) {
    const reason = needIce(g, phase) ?? (g.run!.ice !== p
      ? msg('Only while encountering this ice.') : iceBreakReason(g, p, iceBreakCost))
    if (reason) out.push({
      kind: 'break', reason, terms: {
        effect: breakLabel(iceBreakCost === -2 ? 2 : 1),
        cost: iceBreakCost >= 0 ? msg('{0}₡', iceBreakCost) : clickAmount(-iceBreakCost),
      },
    })
  }
  if (!b) return out
  const ice = phase === 'encounter-ice' ? g.run?.ice : undefined
  const val = (v: number | Value) => typeof v === 'number' ? v : v(g, p, ice)
  if (b.breaks !== 0 && !counterBreak) {
    // No target or dynamic interface quote before encountering the ice.
    const count = ice || typeof b.breaks === 'number' ? val(b.breaks) : 0
    const fee = ice || typeof b.breakCost === 'number' ? Math.max(0, val(b.breakCost)) : undefined
    const reason = needIce(g, phase) ?? breakRestriction(g, p)
      ?? interfaceReason(g, b, count) ?? needStrength(g, p)
      ?? needCredits(fee!, g.money('runner', 'ability', p))
    if (reason) out.push({
      kind: 'break', reason,
      terms: { effect: breakLabel(count), cost: fee === undefined ? undefined : msg('{0}₡', fee) },
    })
  }
  const pump = val(b.pump)
  if (pump > 0) {
    const fee = Math.max(0, val(b.pumpCost))
    const reason = paidTiming(phase) ?? needCredits(fee, g.money('runner', 'ability', p))
    if (reason) out.push({ kind: 'pump', terms: { effect: msg('+{0} strength', pump), cost: msg('{0}₡', fee) }, reason })
  }
  return out
}

function iceAbilityBlocked(g: Game, ice: Piece) {
  if (g.blockedIceSubtypes)
    for (const type of g.blockedIceSubtypes) if (g.subtype(ice, type)) return true
  return false
}

type IceBreak = { g: Match; ice: Piece; self: number; per: number; pending?: Run['subs'] }

function* useIce(data: IceBreak): Flow {
  const { g, ice, self, per, pending } = data
  if (pending && (!pending.length || !available(g, ice, ice, pending) || def(ice).iceBreakCost !== self ||
      g.mod('nonBreaker', ice) || iceAbilityBlocked(g, ice) ||
      (self < 0 ? g.runner.clicks < -self : g.money('runner') < self))) return
  const batch = pending?.splice(0, per)
  if (self < 0) g.changeClicks('runner', self, ice, 'included')
  const cost = self < 0
    ? g.emit('iceBreakClick', ice)
    : g.controlled('corp', () => g.fund('runner', self, { receipt: 'included' }), ice)
  return yield* breaker.resolve({ ...data, kind: 'ice', payment: { batch } }, cost)
}

// Resolve only the quoted activations, one at a time. A reaction can change
// strength, prices, the abilities in play or even the subroutines themselves.
type PlannedBreak = {
  g: Game; p: Piece; ice: Piece; id: string; pending: Run['subs']
  pump: number; pumpCost: number; times: number; breaks: number; breakCost: number
  alternate?: true
}

function alternateInterface(g: Game, p: Piece, ice: Piece, { breaker, alternateBreak }: Definition) {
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
  if (b && p.id === id && p.zone === 'installed' && p.faceup && !g.run?.flags['noBreak' + p.uid] &&
      (b.type === 'all' || g.subtype(ice, b.type)) &&
      !g.mod('preventBreak', ice) && g.breakLimit(ice, p) > 0 && available(g, p, ice, pending))
    return b
}

function value(g: Game, p: Piece, ice: Piece, v: number | Value) {
  return typeof v === 'number' ? v : v(g, p, ice)
}

function* plannedBoost(data: PlannedBreak): Flow {
  const { g, p, ice, pump, pumpCost, times } = data
  if (!times || g.strength(p) >= g.strength(ice)) return yield* plannedActivation(data)
  const b = usable(data)
  if (!b || value(g, p, ice, b.pump) !== pump ||
      Math.max(0, value(g, p, ice, b.pumpCost)) !== pumpCost ||
      g.money('runner', 'ability', p) < pumpCost) return
  data.times--
  const payment = g.fund('runner', pumpCost, { purpose: 'ability', target: p, reason: { strength: pump } })
  return yield* breaker.resolve({ ...data, kind: 'plan', payment: 'pump' }, payment)
}

function* plannedActivation(data: PlannedBreak): Flow {
  const { g, p, ice, breaks, breakCost, pending } = data
  const rule = def(p).counterBreak
  if (rule) {
    // Regenerate the printed activation after every payment or break. Do
    // not fall back to trashing the card if the next counter is gone.
    if (p.id !== data.id || p.zone !== 'installed' || !p.faceup || !available(g, p, ice, pending)) return
    const option = def(p).abilities?.(g, p, 'runner', 'encounter-ice')
      .find(o => o.breakCount && o.abilityMode === rule.mode)
    const count = Math.min(breaks, pending.length)
    if (!option?.breakSelected || option.breakCount! < count || rule.amount !== breaks) return
    const selected = pending.splice(0, count).map(s => g.run!.subs.indexOf(s))
    const breaking = option.breakSelected(selected)
    if (pending.length) return yield* breaker.resolve({ ...data, kind: 'plan' }, breaking)
    return yield* breaking
  }
  const b = usable(data)
  if (!b || g.strength(p) < g.strength(ice) ||
      value(g, p, ice, b.breaks) !== breaks ||
      Math.max(0, value(g, p, ice, b.breakCost)) !== breakCost ||
      g.money('runner', 'ability', p) < breakCost) return
  const cost = g.fund('runner', breakCost, { purpose: 'ability', target: p, receipt: 'included' })
  return yield* breaker.resolve({ ...data, kind: 'plan', payment: 'break' }, cost)
}

export function breakers(g: Match, abilities: Option[] = []): Option[] {
  const r = g.run!,
    ice = r.ice!,
    money = g.money('runner')
  const opts: Option[] = []
  const left = r.subs.filter((s) => !s.broken && !s.fired).length
  const self = def(ice).iceBreakCost
  if (self !== undefined && !iceBreakReason(g, ice, self)) {
    const per = self === -2 ? 2 : 1
    const price = self >= 0 ? msg('{0}₡', self) : named(self === -1 ? '{n} click' : '{n} clicks', { n: -self })
    const afford = self < 0 ? Math.floor(g.runner.clicks / -self) : self ? Math.floor(money / self) : left
    opts.push({
      ...action('runner-ability',
        joinMessages([breakLabel(per), price]),
        ice, () => useIce({ g, ice, self, per })),
      breakCount: per,
      creditCost: self >= 0 ? self : undefined,
      breakQuote: quote(g, ice, afford, 0, Math.max(0, self), per, Math.max(0, -self)),
      breakSelected: subs => useIce({ g, ice, self, per, pending: subs.map(i => r.subs[i]) }),
    })
  }
  for (const p of g.rig) {
    if (!p.faceup) continue
    const d = def(p)
    const { breaker: standard, counterBreak: rule } = d
    const alternate = alternateInterface(g, p, ice, d)
    const b = alternate ?? standard
    if (!b && !rule) continue
    const special = rule ?? (alternate && d.alternateBreak)
    const manual = special && abilities.find(o => o.card === p.uid && o.breakCount && o.abilityMode === special.mode)
    const money = g.money('runner', 'ability', p)
    const val = (v: number | Value) => value(g, p, ice, v)
    const pump = b ? val(b.pump) : 0,
      pumpCost = b ? Math.max(0, val(b.pumpCost)) : 0,
      breakCost = b ? Math.max(0, val(b.breakCost)) : 0,
      breaks = rule?.amount ?? val(b!.breaks)
    // A legal manual interface already met any strength or hosting test.
    const diff = manual ? 0 : g.strength(ice) - g.strength(p)
    const charges = rule ? Math.floor((p.counters[rule.counter] ?? 0) / rule.cost) : Infinity
    // This is a preview on the ordinary pump. Trashing each chosen card
    // can open a reaction before the counter-funded break is available.
    if (rule && diff > 0 && charges > 0) {
      const grip = abilities.find(o => o.card === p.uid && o.gripPump)
      if (grip?.gripPump && canPumpToBreak(g, p)) {
        const cards = Math.ceil(diff / grip.gripPump)
        const cost = quote(g, p, charges, 0, 0, breaks)
        if (cards <= g.runner.hand.length && cost.max)
          grip.gripBreak = { ...cost, cards, breakCounter: { type: rule.counter, count: rule.cost } }
      }
    }
    // Use only an available printed pump. Counters on another copy (or
    // counters for a different ability) cannot pay for this shortcut.
    const token = diff > 0 && !pump ? abilities.find(o => o.card === p.uid && o.message?.kind === 'counterPump') : undefined
    const counterBoost = token?.message?.kind === 'counterPump'
      ? { type: token.message.type, count: Math.ceil(diff / counterStrength) } : undefined
    const times = diff <= 0 || counterBoost ? 0 : pump <= 0 ? Infinity : Math.ceil(diff / pump)
    const max = g.breakLimit(ice, p)
    const valid =
      !breakRestriction(g, p, left, max) &&
      (!counterBoost || p.counters[counterBoost.type] >= counterBoost.count) &&
      charges > 0 &&
      (rule ? breaks > 0 && (!!manual || (diff > 0 && !!b && g.subtype(ice, b.type))) : !interfaceReason(g, b!, breaks))
    const boost = () => boostStrength(g, p, pumpCost, pump)
    let selective: Pick<Option, 'breakQuote' | 'breakSelected'> | undefined
    if (valid && Number.isFinite(times) && money >= times * pumpCost + breakCost) {
      const quick = function* (subs?: number[]): Flow {
        const pending = subs?.map((i) => r.subs[i]) ?? r.subs.filter((s) => !s.fired && !s.broken)
        const plan: PlannedBreak = { g, p, ice, pending, id: p.id, times, pump, pumpCost, breaks, breakCost }
        if (alternate) plan.alternate = true
        if (counterBoost) {
          // Counter pumps settle synchronously. Use the same activation as
          // a manual boost before entering the interruptible credit payments.
          if (!usable(plan) || p.counters[counterBoost.type] < counterBoost.count) return
          for (let i = 0; i < counterBoost.count && g.strength(p) < g.strength(ice); i++)
            boostWithCounter(g, p, counterBoost.type)
        }
        return yield* plannedBoost(plan)
      }
      const spend = times * pumpCost
      const afford = Math.min(charges, breakCost ? Math.floor((money - spend) / breakCost) : left)
      if (r.subs.length > 1) {
        const breakQuote = quote(g, p, afford, spend, breakCost, breaks)
        if (counterBoost) breakQuote.counterBoost = counterBoost
        if (rule) breakQuote.breakCounter = { type: rule.counter, count: rule.cost }
        selective = { breakSelected: quick, breakQuote }
        if (token) Object.assign(token, selective)
        if (manual) Object.assign(manual, selective)
      }
      const total = spend + Math.ceil(left / breaks) * breakCost
      if (left <= max && left <= afford * breaks && money >= total) {
        const full = action('dynamic-ability', msg('Fully break {0}', cardName(ice)), p, quick)
        full.dynamic = 'auto-pump-and-break'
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
        opts.push(full)
      }
      // The ordinary printed batch remains a separate manual choice.
      // Only the preferred interface gets the multi-activation quote.
      if (diff <= 0 && !rule && standard && (!alternate || standard.type === 'all' || g.subtype(ice, standard.type))) {
        const per = alternate ? val(standard.breaks) : breaks
        const price = alternate ? Math.max(0, val(standard.breakCost)) : breakCost
        if (per > 0 && !needCredits(price, money)) opts.push({
          ...priced(action(
            'ability',
            breakLabel(per),
            p,
            function* () {
              const cost = g.fund('runner', price, { purpose: 'ability', target: p, receipt: 'included' })
              return yield* breaker.resolve({ kind: 'single', g, p, ice, per, price }, cost)
            },
          ), price),
          ...(!alternate && selective),
          breakCount: per,
          secondary: left === 1 && left <= max,
          [choiceValue]: 'break',
        })
      }
    }
    if (pump > 0 && !needCredits(pumpCost, money))
      opts.push({
        dynamic: 'pump',
        ...priced(action('ability', msg('+{0} strength', pump), p, boost), pumpCost),
        ...(diff > 0 && selective),
      })
  }
  return opts
}
