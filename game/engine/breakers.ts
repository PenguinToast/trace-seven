import type { Flow, Game, Option, Piece, Value } from './api.ts'
import { choiceValue } from './api.ts'
import { action, def, sub, title } from './pieces.ts'

// Rank the private menu without deleting a legal activation.
export function rankPumps(g: Game, all: Option[], encounter: boolean) {
  for (const o of all) {
    if (o.dynamic !== 'pump') continue
    const p = g.rig.find((t) => t.uid === o.card)
    if (!p) continue
    const ice = encounter ? g.run?.ice : undefined
    if (def(p).pumpBenefit?.(g, p, ice)) continue
    if (!ice || !usefulPump(g, p)) o.secondary = true
  }
}

function usefulPump(g: Game, p: Piece) {
  const r = g.run!
  const ice = r.ice!
  if (
    !r.subs.some((s) => !s.broken && !s.fired) ||
    g.strength(p) >= g.strength(ice) ||
    g.flags['noBreak' + p.uid] ||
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
    const suffix = retained ? ' · this run' : ' · expires immediately'
    const value = (v: number | Value) => (typeof v === 'number' ? v : v(g, p))
    const pump = value(b.pump)
    const fee = Math.max(0, value(b.pumpCost))
    if (pump > 0 && fee <= g.money('runner', 'ability', p))
      options.push({
        dynamic: 'pump',
        ...action('ability', '+' + pump + ' strength · ' + fee + ' cr' + suffix, p, function* () {
          yield* g.fund('runner', fee, 'ability', p)
          g.boost(p, pump)
        }),
      })
    for (const a of def(p).abilities?.(g, p, 'runner', 'outside-pump') ?? [])
      if (a.dynamic === 'pump') options.push({ id: p.id, card: p.uid, ...a, label: a.label + suffix })
  }
  return options
}
export function breakers(g: Game, payIceCost: (cost: number) => Flow): Option[] {
  const r = g.run!,
    ice = r.ice!,
    money = g.money('runner')
  const opts: Option[] = []
  const left = r.subs.filter((s) => !s.broken && !s.fired).length
  const self = def(ice).iceBreakCost
  if (
    !(g.flags.noBioroid && sub(ice, 'bioroid')) &&
    left &&
    self !== undefined &&
    !g.mod('nonBreaker', ice) &&
    (self >= 0 ? money >= self : g.runner.clicks >= -self) &&
    g.breakLimit(ice, ice) > 0
  )
    opts.push(
      action(
        'runner-ability',
        'Break ' + (self === -2 ? 'up to 2' : '1') + ' · ' + (self < 0 ? -self + ' click' : self + ' cr'),
        ice,
        function* () {
          if (self < 0) {
            g.runner.clicks += self
            yield* g.emit('iceBreakClick', ice)
          } else yield* payIceCost(self)
          yield* g.breakSubs(ice, self === -2 ? 2 : 1)
        },
      ),
    )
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
      !g.flags['noBreak' + p.uid] &&
      (b.type === 'all' || g.subtype(ice, b.type))
    const boost = function* () {
      yield* g.fund('runner', pumpCost, 'ability', p)
      g.boost(p, pump)
    }
    if (valid) {
      const total = (times ? times * pumpCost : 0) + Math.ceil(left / breaks) * breakCost
      if (left <= max && money >= total && Number.isFinite(times))
        opts.push({
          ...action('dynamic-ability', 'Fully break ' + title(ice) + ' · ' + total + ' cr', p, function* () {
            // The shortcut grants permission for exactly the quoted plays.
            // Resolve payments and reactions individually. Return priority
            // if a reaction changes the price, target or ability.
            const usable = () =>
              !r.ended &&
              !r.flags.redirected &&
              !r.flags.bypass &&
              r.ice === ice &&
              ice.rezzed &&
              p.zone === 'installed' &&
              def(p).breaker === b &&
              !g.flags['noBreak' + p.uid] &&
              (b.type === 'all' || g.subtype(ice, b.type)) &&
              !g.mod('preventBreak', ice) &&
              g.breakLimit(ice, p) > 0 &&
              r.subs.some((s) => !s.fired && !s.broken)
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
            for (let n = 0; n < left; n += breaks) {
              if (
                !usable() ||
                g.strength(p) < g.strength(ice) ||
                val(b.breaks) !== breaks ||
                Math.max(0, val(b.breakCost)) !== breakCost ||
                g.money('runner', 'ability', p) < breakCost
              )
                return
              yield* g.fund('runner', breakCost, 'ability', p)
              yield* g.breakSubs(p, breaks, true)
            }
          }),
          dynamic: 'auto-pump-and-break',
        })
      if (diff <= 0 && money >= breakCost)
        opts.push({
          ...action(
            'ability',
            'Break ' +
              (breaks === 1 ? '1' : breaks >= 999 ? 'any number' : 'up to ' + breaks) +
              ' · ' +
              breakCost +
              ' cr',
            p,
            function* () {
              yield* g.fund('runner', breakCost, 'ability', p)
              yield* g.breakSubs(p, breaks)
            },
          ),
          secondary: left === 1 && left <= max,
          [choiceValue]: 'break',
        })
    }
    if (pump > 0 && money >= pumpCost)
      opts.push({
        dynamic: 'pump',
        ...action('ability', '+' + pump + ' strength · ' + pumpCost + ' cr', p, boost),
      })
  }
  return opts
}
