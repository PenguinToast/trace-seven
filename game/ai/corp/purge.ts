import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { breakGrowth } from '../breakDiscounts.ts'
import { activeBreakers, iceEffects, iceFee } from '../encounters.ts'
import { gripChance } from '../opponent.ts'
import { publicRunCredits } from '../runEconomy.ts'
import { counters, isAgenda, type Pick, plan, remote, skip, spec, strength, threat } from '../shared.ts'
import { cashEvents } from '../traits.ts'
import { centralAccesses } from './agendaRisk.ts'
import { centralDanger } from './centralAccess.ts'
import { scoringDefense } from './defense.ts'
import { withIce } from './hqCover.ts'

const count = (f: Face) => counters(f, 'virus')
const hint = (f: Face) => f.id && !f.suppressed && f.hostedState !== 'held' ? cardHints[f.id] : undefined

// A purge now still leaves a growing program with its next start-of-turn
// counter. In particular, Botulus can still break a lone subroutine.
function project(x: Context, clear: (f: Face) => boolean, start: boolean) {
  function update(f: Face) {
    const growth = start && !breakGrowth(x, f) ? hint(f)?.virus?.growth ?? 0 : 0
    const n = (clear(f) ? 0 : count(f)) + growth
    return n === count(f) ? f : { ...f, counters: { ...f.counters, virus: n } }
  }
  function ice(f: Face) {
    const restored = [f, ...f.hosted ?? []].reduce((n, t) =>
      n + (clear(t) && hint(t)?.virus?.weakensIce ? count(t) : 0), 0)
    return { ...update(f), hosted: f.hosted?.map(update), strength: strength(f) + restored }
  }
  const v = { ...x.v, rig: x.v.rig.map(update),
    servers: x.v.servers.map(s => ({ ...s, ice: s.ice.map(ice) })) }
  return { ...x, v, breakers: activeBreakers(v) }
}

export const afterPurge = (x: Context) => project(x, () => true, true)

// An affordable replacement in the unknown grip can undo some of the
// tempo loss. Only use remaining copies and public hand and stack sizes.
function replaceable(x: Context) {
  const { opponent, v: { runner: r } } = x
  if (!opponent?.list || !r.hand.length) return 0
  let copies = 0
  for (const id of cashEvents)
    if ((cards[id].cost ?? 0) <= r.credits) copies += opponent.possible(id)
  return gripChance(r, copies)
}

function purgeIncome(x: Context) {
  let income = 0
  for (const f of x.v.corp.scored) {
    const effect = hint(f)?.onPurge
    if (effect && 'firstGain' in effect && !f.turnLimits?.[0]?.used) income += effect.firstGain
  }
  return income
}

// Compare the best threatened route before and after clearing. A Runner
// can spend the same Leech counter on only one of those servers.
function routeValue(x: Context, clear: (f: Face) => boolean, start: boolean, bank: number, cash: number, fallback: number) {
  const before = start ? project(x, () => false, true) : x
  const after = project(x, clear, start)
  const { runner: r, run } = x.v
  const setup = start ? 3 : Math.max(0, r.clicks - 1)
  let tax = 0, extra = 0, protectsWin = false
  for (const [i, s] of before.v.servers.entries()) {
    if (run && run.server !== s.id) continue
    const risk = x.strategy.breach(s)
    if (risk && !risk.hit) continue
    const next = after.v.servers[i]
    const through = run && !run.position
    if ((s.id === 'rd' || s.id === 'hq') && (through || !s.ice.some(f => !f.rezzed && hint(f)?.purgeOnRez && iceFee(x, f, s) <= bank))) {
      const width = Math.min(s.id === 'hq' ? x.v.corp.hand.length : x.v.corp.deck, centralAccesses(before.v, s))
      extra = Math.max(extra, width - centralAccesses(after.v, next))
    }
    if (!s.ice.length || through) continue
    const guard = scoringDefense(before, s, x.v.corp.credits)
    const available = r.credits + (run ? run.credits ?? 0 : setup + publicRunCredits(x.v, s))
    const canCash = !run && setup > 0
    if (guard.stop || guard.tax > available + (canCash ? cash : 0)) continue
    const reset = scoringDefense(after, next, bank)
    if (guard.tax <= available) tax = Math.max(tax, reset.stop ? 6 : Math.min(5, reset.tax - guard.tax))
    if (risk?.win && (reset.stop || reset.tax > available + (canCash ? fallback : 0))) protectsWin = true
  }
  return { tax, extra, protectsWin }
}

// Removing counters from one card is not a purge. It leaves the other
// cards and all purge reactions alone.
export function virusValue(x: Context, target?: Face, bank = x.v.corp.credits) {
  const { corp: c, runner: r, active, window, servers, rig } = x.v
  const clear = (t: Face) => !target || t.uid === target.uid
  const start = active === 'corp' || window === 'start-window'
  let cash = 0, available = 0, fallback = 0
  let total = 0, removed = 0, drawCost = 0
  let bill = 0, protection = 0, reprice = false
  function evaluate(f: Face, ice?: Face, s?: Server) {
    if (f.hostedState === 'held') return
    const rule = hint(f), effect = rule?.onPurge, virus = rule?.virus
    const growth = start ? virus?.growth ?? 0 : 0
    if (spec(f)?.side === 'runner') total += count(f) + growth
    if (virus?.drawCost) drawCost = virus.drawCost
    if (virus?.cashPerCounter) {
      // Compare cashing out with taking a basic credit in the same click.
      const rate = virus.cashPerCounter
      available += Math.max(0, (count(f) + growth) * rate - 1)
      fallback += Math.max(0, ((clear(f) ? 0 : count(f)) + growth) * rate - 1)
    }
    if (!clear(f)) return
    if (!target && effect) {
      if ('trashHQ' in effect) bill += effect.trashHQ
      if ('trashBypass' in effect && ice && s && !spec(ice).subtypes.includes('barrier') &&
          (!x.v.run || x.v.run.server === s.id) && (ice.rezzed || iceFee(x, ice, s) <= bank) &&
          x.strategy.breach(s)?.hit && iceEffects(ice, s).some(fx => fx?.end === 'run'))
        protection = Math.max(protection, 4)
    }
    const n = count(f)
    if (!n) return
    if (spec(f)?.side === 'runner') removed += n
    cash += n * (virus?.cashPerCounter ?? 0)
    if (start && ice?.rezzed && virus?.derezAt && n + (virus.growth ?? 0) >= virus.derezAt)
      protection = Math.max(protection, spec(ice).cost ?? 0)
    if (virus?.weakensIce || rule?.access || rule?.discount || spec(f)?.subtypes.includes('icebreaker')) reprice = true
  }
  for (const f of rig) evaluate(f)
  for (const s of servers) for (const ice of s.ice) {
    evaluate(ice)
    for (const f of ice.hosted ?? []) evaluate(f, ice, s)
  }
  const income = target ? 0 : purgeIncome(x)
  const { tax, extra, protectsWin } = reprice || cash
    ? routeValue(x, clear, start, bank + income, available, fallback)
    : { tax: 0, extra: 0, protectsWin: false }
  const draw = start && drawCost && total >= drawCost && total - removed < drawCost ? 2 : 0
  const lost = Math.min(bill, c.hand.length)
  const penalty = lost * (c.hand.some(isAgenda) ? 5 : 2)
  const funds = Math.min(cash, Math.max(0, 10 - r.credits)) * (cash ? 1 - 0.35 * replaceable(x) : 0)
  const value = funds + Math.max(tax, protection) + 2 * extra + draw + income - penalty
  return { value, cash, income, extra, penalty, protection, draw, protectsWin }
}

// Keep the first affordable layer on an exposed central. Spending all
// three clicks on a purge leaves that server open even to a broke Runner.
function needsIce(x: Context) {
  return x.v.servers.some(s => {
    if (s.ice.length || (s.id !== 'hq' && s.id !== 'rd')) return false
    const risk = x.strategy.breach(s)
    return risk?.hit && (risk.win || (s.id === 'rd' ? x.strategy.multiRD : x.strategy.multiHQ)) &&
      x.v.actions.some(a => {
        if (a.kind !== 'play' || a.server !== s.id || a.secondary) return false
        const ice = x.face(a.card)
        return ice && spec(ice).type === 'ice' && iceFee(x, ice, s) <= x.v.corp.credits
      })
  })
}

// Even without a deck list, the Corp can see when virus counters
// have made its scoring remote free to enter. Price the reset after
// turn-start regrowth before spending an otherwise idle turn on it.
export function reopensRemote(x: Context) {
  const { corp, servers } = x.v
  if (corp.deck < 2 || !corp.hand.some(isAgenda) || x.m.lastPurge === x.v.turn - 1) return false
  const sites = servers.filter(s => remote(s) && s.ice.length && !s.root.some(f => spec(f).type === 'asset'))
  if (!sites.length || sites.some(s => scoringDefense(x, s, corp.credits).tax >= 1.3)) return false
  const after = afterPurge(x)
  return !virusValue(x).penalty && sites.some(s => {
    const guard = scoringDefense(after, after.v.servers[servers.indexOf(s)], corp.credits)
    return guard.stop || guard.tax >= 5
  })
}

export function basicPurge(x: Context) {
  const { value, extra, income, penalty, protectsWin } = virusValue(x)
  const { corp: c } = x.v
  if (value < 2) return skip
  if (extra >= 4 && !penalty) {
    const rd = x.server('rd')
    if (rd && x.strategy.breach(rd)?.win) {
      const guard = scoringDefense(x, rd, c.credits)
      if (!guard.stop && guard.tax <= x.v.runner.credits)
        return plan(12.5, 'Purge before a cheap multiaccess can win the game.')
    }
  }
  if (extra >= 3 && value >= 6) return plan(extra >= 4 ? 10.6 : 7.6,
    x.v.rig.some(f => f.id === 'nerve_agent' && count(f)) && x.v.corp.hand.some(isAgenda)
      ? 'Protect agendas in HQ from repeated random accesses.' : 'Cut the extra accesses on R&D.')
  if (needsIce(x)) return skip
  if (protectsWin && !penalty) return plan(8.6, 'Prevent a winning steal before the Runner can cash out or get through.')
  if (income >= 4 && !penalty && c.credits < 8)
    return plan(7.5, 'Collect the purge reward and clear virus counters.')
  if (value < 5 || c.credits < 4 || c.hand.filter(isAgenda).length >= 3) return skip
  return plan(Math.min(7.6, value - 0.5), 'Deny more income and cheap runs than three clicks can buy.')
}

// A purge can buy the same single turn over and over against growing
// viruses. Check whether one legal install closes the winning routes
// even with the counters intact. Price the thinner HQ and the rez bank
// together, and keep the purge if it also needs to defend Archives.
export function coverInsteadOfPurge(x: Context, best: Pick, options: Pick[]): Pick {
  if (best.action.kind !== 'purge' || !x.opponent?.list || x.roots.some(isAgenda) ||
      x.v.corp.discard.some(isAgenda) || !centralDanger(x)) return best
  let cover: Pick | undefined
  for (const p of options) {
    const a = p.action
    if (a.kind !== 'play' || (a.server !== 'hq' && a.server !== 'rd') ||
        (cover && p.score <= cover.score)) continue
    const f = x.face(a.card)
    if (!f || spec(f).type !== 'ice') continue
    const s = x.server(a.server)!
    const { next, covered } = withIce(x, s, f)
    if (iceFee(next, f, covered) <= next.v.corp.credits && !centralDanger(next)) cover = p
  }
  return cover ? { ...cover, score: best.score, reason: 'Cut the risk of a winning steal across the Runner’s next turn.' } : best
}

export function paidPurge(x: Context, s: Server | undefined, cost: number) {
  const { active, window, runner, run, corp } = x.v
  if (active !== 'runner' || !window || !['response', 'start-window', 'initiation', 'approach-server'].includes(window))
    return false
  const bank = corp.credits - cost
  const { value, extra, cash, protection, draw, protectsWin, income } = virusValue(x, undefined, bank)
  if (window === 'approach-server' && run?.server === s?.id && !extra) return false
  if (window === 'start-window' && !protection && !draw) return false
  if (window === 'response' && (!runner.clicks || !cash)) return false
  if (value < 2) return false
  if (protectsWin) return true
  if (cost && x.v.servers.some(site => {
    if (!site.ice.length || !x.strategy.breach(site)?.hit) return false
    const guard = scoringDefense(x, site, corp.credits)
    return guard.paid > bank + income && guard.tax >= 3
  })) return false
  return value >= cost + 2 || (extra >= 2 && value >= 3) || protection > cost
}

export function counterValue(x: Context, target: Face) {
  const { value, protectsWin } = virusValue(x, target)
  return value + (protectsWin ? 6 : 0)
}

export function clearOne(x: Context, installed?: Face) {
  if (installed && threat(x.v) < 3) return skip
  const targets = [...x.v.rig, ...x.v.servers.flatMap(s => s.ice.flatMap(f => [f, ...f.hosted ?? []]))]
  let best = 0
  for (const f of targets) if (count(f)) best = Math.max(best, counterValue(x, f))
  return best >= 3 ? plan(Math.min(10, best + 3), 'Clear the most valuable virus counters with one click.') : skip
}
