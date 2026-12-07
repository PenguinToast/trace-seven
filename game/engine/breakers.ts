import { InvalidBreak } from './errors.ts'
import { cardName, english, joinMessages, labeled, msg, named, type Message } from './messages.ts'
import type { BreakPlan, BreakQuote } from '../types.ts'
import { canBreak } from './breakPlan.ts'
import type { Definition, Effect, Flow, Game, Option, Piece, Run, Value } from './api.ts'
import { canBreak as canUseTool, choiceValue } from './api.ts'
import { action, def, priced, title } from './pieces.ts'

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
  const b = d.breaker
  return (
    !!b &&
    (b.type === 'all' || g.subtype(ice, b.type)) &&
    (typeof b.breaks !== 'function' || b.breaks(g, p, ice) > 0)
  )
}

export function outsidePumps(g: Game, all: boolean) {
  const options: Option[] = []
  for (const p of g.rig) {
    const b = def(p).breaker
    if (!b) continue
    const retained = g.run && g.mod('retainBoost', p)
    if (!all && !retained) continue
    const suffix = msg(retained ? 'this run' : 'expires immediately')
    const value = (v: number | Value) => (typeof v === 'number' ? v : v(g, p))
    const pump = value(b.pump)
    const fee = Math.max(0, value(b.pumpCost))
    if (pump > 0 && fee <= g.money('runner', 'ability', p))
      options.push({
        dynamic: 'pump',
        creditCost: fee,
        ...action('ability', joinMessages([msg('+{0} strength', pump), msg('{0}₡', fee), suffix]), p, function* () {
          yield* g.fund('runner', fee, { purpose: 'ability', target: p, reason: { strength: pump } })
          g.boost(p, pump)
        }),
      })
    for (const a of def(p).abilities?.(g, p, 'runner', 'outside-pump') ?? [])
      if (a.dynamic === 'pump') options.push({ id: p.id, card: p.uid, ...a, ...labeled(joinMessages([a.labelMessage, suffix])) })
  }
  return options
}

export { InvalidBreak }

// Validate before resuming a suspended generator. The wire carries no prices.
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

// The caller has checked the card's requirements. Both paths use its normal
// payment, including trash effects and delayed abilities, exactly once.
export function singleBreak(
  g: Game, p: Piece, per: number, otherCost: Message, pay: Effect, perSub = false,
): Pick<Option, 'exec' | 'breakCount' | 'breakQuote' | 'breakSelected'> {
  const r = g.run!, ice = r.ice!
  const use = function* (subs?: number[]) {
    const batch = subs?.map((i) => r.subs[i])
    if (perSub) yield* g.fund('runner', per, { purpose: 'ability', target: p, receipt: 'included' })
    yield* pay(g, p)
    if (!batch || available(g, p, ice, batch)) yield* g.breakSubs(p, per, batch, perSub ? per : 0)
  }
  if (r.subs.length < 2) return { exec: use, breakCount: per }
  const breakQuote = quote(g, p, 1, 0, perSub ? per : 0, per)
  if (perSub) breakQuote.exact = per
  breakQuote.otherCostMessage = perSub ? msg('{0}₡ + {1}', per, otherCost) : otherCost
  breakQuote.otherCost = english(breakQuote.otherCostMessage)
  return { exec: use, breakCount: per, breakSelected: use, breakQuote }
}

export function toolBreak(
  label: string, per: number, cost: string, pay: Effect, enabled: (g: Game, p: Piece) => boolean,
): NonNullable<Definition['abilities']> {
  return (g, p, side, phase) =>
    side === 'runner' && phase === 'encounter-ice' && canUseTool(g, p) && enabled(g, p)
      ? [{ kind: 'ability', ...labeled(msg(label)), ...singleBreak(g, p, per, msg(cost), pay) }]
      : []
}

function iceAbilityBlocked(g: Game, ice: Piece) {
  if (g.blockedIceSubtypes)
    for (const type of g.blockedIceSubtypes) if (g.subtype(ice, type)) return true
  return false
}

export function breakers(g: Game, payIceCost: (cost: number) => Flow): Option[] {
  const r = g.run!,
    ice = r.ice!,
    money = g.money('runner')
  const opts: Option[] = []
  const left = r.subs.filter((s) => !s.broken && !s.fired).length
  const self = def(ice).iceBreakCost
  if (
    !iceAbilityBlocked(g, ice) &&
    left &&
    self !== undefined &&
    !g.mod('nonBreaker', ice) &&
    (self >= 0 ? money >= self : g.runner.clicks >= -self) &&
    g.breakLimit(ice, ice) > 0
  ) {
    const per = self === -2 ? 2 : 1
    const price = self >= 0 ? msg('{0}₡', self) : named(self === -1 ? '{n} click' : '{n} clicks', { n: -self })
    const afford = self < 0 ? Math.floor(g.runner.clicks / -self) : self ? Math.floor(money / self) : left
    const use = function* (batch?: Run['subs']) {
      if (self < 0) {
        g.changeClicks('runner', self, ice, 'included')
        yield* g.emit('iceBreakClick', ice)
      } else yield* payIceCost(self)
      if (!batch || available(g, ice, ice, batch)) yield* g.breakSubs(ice, per, batch)
    }
    opts.push({
      ...action('runner-ability',
        joinMessages([self === -2 ? msg('Break up to {0}', 2) : msg('Break {0}', 1), price]),
        ice, use),
      breakCount: per,
      creditCost: self >= 0 ? self : undefined,
      breakQuote: quote(g, ice, afford, 0, Math.max(0, self), per, Math.max(0, -self)),
      breakSelected: function* (subs) {
        const pending = subs.map((i) => r.subs[i])
        while (pending.length) {
          if (
            !available(g, ice, ice, pending) || def(ice).iceBreakCost !== self ||
            g.mod('nonBreaker', ice) || iceAbilityBlocked(g, ice) ||
            (self < 0 ? g.runner.clicks < -self : g.money('runner') < self)
          ) return
          yield* use(pending.splice(0, per))
        }
      },
    })
  }
  for (const p of g.rig) {
    const b = def(p).breaker
    if (!b) continue
    const money = g.money('runner', 'ability', p)
    const val = (v: number | Value) => (typeof v === 'number' ? v : v(g, p, ice))
    const pump = val(b.pump),
      pumpCost = Math.max(0, val(b.pumpCost)),
      breakCost = Math.max(0, val(b.breakCost)),
      breaks = val(b.breaks)
    const diff = g.strength(ice) - g.strength(p)
    const times = diff <= 0 ? 0 : pump <= 0 ? Infinity : Math.ceil(diff / pump)
    const max = g.breakLimit(ice, p)
    const valid =
      !g.mod('preventBreak', ice) &&
      left &&
      breaks > 0 &&
      max > 0 &&
      !g.run?.flags['noBreak' + p.uid] &&
      (b.type === 'all' || g.subtype(ice, b.type))
    const boost = function* () {
      yield* g.fund('runner', pumpCost, { purpose: 'ability', target: p, reason: { strength: pump } })
      g.boost(p, pump)
    }
    let selective: Pick<Option, 'breakQuote' | 'breakSelected'> | undefined
    if (valid && Number.isFinite(times) && money >= times * pumpCost + breakCost) {
      // Both shortcuts authorize only the quoted plays. Resolve payments and
      // reactions individually. Stop if a reaction changes the price, target
      // or ability. The full break retains its ordinary top-to-bottom order.
      const quick = function* (subs?: number[]) {
        const pending = subs?.map((i) => r.subs[i]) ?? r.subs.filter((s) => !s.fired && !s.broken)
        const usable = () =>
          !r.ended && !r.flags.redirected && !r.flags.bypass &&
          r.ice === ice && ice.rezzed && p.zone === 'installed' &&
          def(p).breaker === b && !g.run?.flags['noBreak' + p.uid] &&
          (b.type === 'all' || g.subtype(ice, b.type)) &&
          !g.mod('preventBreak', ice) && g.breakLimit(ice, p) > 0 &&
          available(g, p, ice, pending)
        for (let n = 0; n < times && g.strength(p) < g.strength(ice); n++) {
          if (
            !usable() ||
            val(b.pump) !== pump ||
            Math.max(0, val(b.pumpCost)) !== pumpCost ||
            g.money('runner', 'ability', p) < pumpCost
          )
            return
          yield* boost()
        }
        for (let n = 0; n < (subs?.length ?? left); n += breaks) {
          if (
            !usable() ||
            g.strength(p) < g.strength(ice) ||
            val(b.breaks) !== breaks ||
            Math.max(0, val(b.breakCost)) !== breakCost ||
            g.money('runner', 'ability', p) < breakCost
          )
            return
          yield* g.fund('runner', breakCost, { purpose: 'ability', target: p, receipt: 'included' })
          if (!available(g, p, ice, pending)) return
          yield* g.breakSubs(p, breaks, pending.splice(0, breaks), breakCost)
        }
      }
      const spend = times * pumpCost
      const afford = breakCost ? Math.floor((money - spend) / breakCost) : left
      if (r.subs.length > 1)
        selective = { breakSelected: quick, breakQuote: quote(g, p, afford, spend, breakCost, breaks) }
      const total = spend + Math.ceil(left / breaks) * breakCost
      if (left <= max && money >= total)
        opts.push({
          ...priced(action('dynamic-ability', msg('Fully break {0}', cardName(title(ice))), p, quick), total),
          dynamic: 'auto-pump-and-break',
        })
      if (diff <= 0)
        opts.push({
          ...priced(action(
            'ability',
            breaks === 1 ? msg('Break {0}', 1) : breaks >= 999 ? msg('Break any number') : msg('Break up to {0}', breaks),
            p,
            function* () {
              yield* g.fund('runner', breakCost, { purpose: 'ability', target: p, receipt: 'included' })
              yield* g.breakSubs(p, breaks, undefined, breakCost)
            },
          ), breakCost),
          ...selective,
          breakCount: breaks,
          secondary: left === 1 && left <= max,
          [choiceValue]: 'break',
        })
    }
    if (pump > 0 && money >= pumpCost)
      opts.push({
        dynamic: 'pump',
        ...priced(action('ability', msg('+{0} strength', pump), p, boost), pumpCost),
        ...(diff > 0 && selective),
      })
  }
  return opts
}
