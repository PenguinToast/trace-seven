import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Server } from '../../types.ts'
import { canPayHistoricalSteal } from '../historicalDamage.ts'
import { breakPool } from '../breakDiscounts.ts'
import type { Context } from '../context.ts'
import { gripChance } from '../opponent.ts'
import { publicRunCredits } from '../runEconomy.ts'
import { installedProgram, stealFee } from '../runner/targets.ts'
import { counters, isAgenda, stealValue, threat } from '../shared.ts'
import { bakerRoute, extraCosts, hqSample, nextTurn } from './accessBudget.ts'
import { agendaRisk, divePrizes } from './agendaRisk.ts'
import { serverDefense } from './defense.ts'

const memo = new WeakMap<Context, number>()
type Price = { clicks: number; credits: number }

// Every run uses a click. A gate and a bioroid can also take clicks
// instead of money. Keep the cheapest continuation at each click count.
function cross(before: Price[], guard: ReturnType<typeof serverDefense>, badPub: number, limit: number) {
  const best: number[] = []
  const { clickBreak, choice } = guard
  for (const prior of before) {
    for (const b of clickBreak ? clickBreak.required ? [clickBreak] : [undefined, clickBreak] : [undefined]) {
      for (const gate of choice ? [0, choice.clicks] : [0]) {
        const clicks = prior.clicks + 1 + (b?.clicks ?? 0) + gate
        if (clicks > limit) continue
        const tax = Math.max(guard.toll, guard.tax - (choice?.tax ?? 0) - (b?.tax ?? 0))
        const cost = prior.credits + Math.max(0, tax + (gate ? 0 : choice?.credits ?? 0) - badPub)
        best[clicks] = Math.min(best[clicks] ?? Infinity, cost)
      }
    }
  }
  return best.flatMap((credits, clicks) => ({ clicks, credits }))
}

function prizes(x: Context, site: Server) {
  const { v } = x, { runner, corp } = v
  const need = runner.goal - runner.points
  const fee = stealFee(x, Math.max(0, ...site.root.filter(isAgenda).map(f => counters(f))), site)
  const seen = site.id === 'hq' ? corp.hand : site.id === 'archives' ? corp.discard : site.root
  const titles = extraCosts.filter(id => site.id === 'rd' ? v.decklist?.[id] || x.rd?.includes(id) : seen.some(f => f.id === id))
  // Price a paid steal on each server separately. On a fee-bearing
  // line only count the best single steal, never two for one payment.
  return ['', ...titles].map(id => {
    const rule = cardHints[id]?.stealCost
    const saved: number[][] = []
    function tail(draws: number) {
      if (saved[draws]) return saved[draws]
      const odds = [1]
      for (let p = 1; p <= need; p++) {
        const eligible = (card: string) => canPayHistoricalSteal(v, card, runner.hand.length) && (!cardHints[card]?.stealCost || card === id) &&
          ((!id && !fee) || stealValue(card, site.id === 'archives') >= p)
        const shifted = { ...v, runner: { ...runner, points: runner.goal - p } }
        odds[p] = agendaRisk(shifted, site, draws, undefined, eligible, x.rd)?.win ?? 0
        if (!odds[p]) break
      }
      return saved[draws] = odds
    }
    return { credits: fee + (rule?.credits ?? 0), clicks: rule?.clicks ?? 0, trash: Number(!!rule?.trashProgram), tail }
  })
}

// tail[k] is the chance of at least k points. Require exactly p
// points on the first pile, including zero, or a win there outright.
function combined(a: number[], b: number[], need: number) {
  let win = a[need] ?? 0
  for (let p = 0; p < need && p < a.length; p++)
    win += (a[p] - (a[p + 1] ?? 0)) * (b[need - p] ?? 0)
  return win
}

type Dive = { chance: number; hit: number; win: number; split: number }
const dives = new WeakMap<Context, Dive | undefined>()

export function deepDive(x: Context) {
  if (!x.opponent?.list?.deep_dive || x.v.active !== 'corp' || x.v.side !== 'corp') return
  if (!dives.has(x)) dives.set(x, diveRoute(x))
  return dives.get(x)
}

function diveRoute(x: Context): Dive | undefined {
  const { v, opponent } = x, { runner, corp } = v
  const held = opponent!.held ?? []
  const chance = held.includes('deep_dive') ? 1 :
    gripChance({ ...runner, hand: runner.hand.slice(held.length) }, opponent!.possible('deep_dive'))
  if (!chance || !corp.deck) return
  const { clicks: regular, bank, accessWidth, rig } = nextTurn(v)
  // Trashing Hannah nets a click. Swift alone is insufficient:
  // Deep Dive is not a run event.
  const clicks = regular + Number(rig.some(f => f.id === 'hannah_wheels_pilintra'))
  const sites = ['hq', 'rd', 'archives'].map(id => v.servers.find(s => s.id === id)!)
  const [hq] = sites
  const bad = corp.badPub ?? 0
  const pool = breakPool(x)
  let budget = corp.credits
  let routes = [{ clicks: 0, credits: 0 }]
  for (const site of sites) {
    if (!site) return
    // The Corp can decline an earlier rez to keep a hard stop funded.
    if (budget < corp.credits && serverDefense(x, site, corp.credits).stop) return
    const guard = serverDefense(x, site, budget, undefined, pool)
    if (guard.stop) return
    budget -= guard.paid
    routes = cross(routes, guard, bad, clicks - 1)
    if (!routes.length) return
  }
  const need = runner.goal - runner.points
  const fee = stealFee(x)
  const hand = stealFee(x, 0, hq) ? [1] : prizes(x, hq)[0].tail(accessWidth(hq, 1, '', 0))
  const archives = stealFee(x, 0, sites[2]) ? 0 : corp.discard.reduce((n, f) =>
    n + (isAgenda(f) && canPayHistoricalSteal(v, f.id!, runner.hand.length) && !cardHints[f.id!]?.stealCost ? stealValue(f.id!, true) : 0), 0)
  const funds = publicRunCredits(v, hq) - bad
  const out = { chance, hit: 0, win: 0, split: 0 }
  for (const route of routes) for (const picks of [1, 2]) {
    // The event and second pick each need a click outside the runs.
    // Hosted run credits can cover ice but cannot pay for Deep Dive.
    const spare = clicks - route.clicks - picks
    const cost = Math.max(0, route.credits - funds) + cards.deep_dive.cost! + picks * fee
    if (spare < 0 || bank[spare] < cost) continue
    const eligible = (id: string) => {
      const rule = cardHints[id]?.stealCost
      if (!canPayHistoricalSteal(v, id, runner.hand.length - 1)) return false
      return !rule || (picks === 1 && (!rule.trashProgram || installedProgram(v)) &&
        bank[spare - (rule.clicks ?? 0)] >= cost + (rule.credits ?? 0))
    }
    // The earlier R&D breach shares these cards. Count them only
    // here, alongside free steals from HQ and Archives.
    const rd = divePrizes(v, x.rd ?? [], picks, eligible)
    out.hit = Math.max(out.hit, rd[1])
    out.win = Math.max(out.win, rd[need])
    out.split = Math.max(out.split, combined(hand, rd, Math.max(0, need - archives)))
  }
  return out.hit ? out : undefined
}

// Two different piles with the public rig. Allow the remaining clicks
// to resample HQ or grow Conduit. Never add two whole-turn forecasts.
export function splitDanger(x: Context): number {
  const known = memo.get(x)
  if (known !== undefined) return known
  const { v } = x, { corp } = v
  if (v.side !== 'corp' || v.active !== 'corp' || !x.opponent?.list) return 0
  const sites = v.servers.filter(s => s.id === 'rd' ? corp.deck && (v.decklist || x.rd?.length) :
    (s.id === 'hq' ? corp.hand : s.id === 'archives' ? corp.discard : s.root).some(isAgenda))
  const dive = deepDive(x)
  if (sites.length < 2) return dive ? dive.split * dive.chance : 0
  let best = pairedRuns(x, sites)
  if (dive) best += dive.chance * Math.max(0, dive.split - best)
  memo.set(x, best)
  return best
}

type Samples = { hq: number; rd: number }
const widths = new WeakMap<Context, Samples[]>()
// Inspecting a card spends no steal fee and awards no points.
const inspect: ReturnType<typeof prizes> = [{ credits: 0, clicks: 0, trash: 0, tail: () => [1] }]

// Joint public-rig access, independent of how many agendas are currently
// in HQ. Keep the largest HQ sample for each useful R&D depth.
export function splitAccess(x: Context): Samples[] {
  const { v } = x
  if (!x.opponent?.list || v.active !== 'corp' || v.side !== 'corp' || !v.corp.hand.length || !v.corp.deck) return []
  const cached = widths.get(x)
  if (cached) return cached
  const seen: number[] = [], result: Samples[] = []
  pairedRuns(x, v.servers.filter(s => s.id === 'hq' || s.id === 'rd'), seen)
  let best = 0
  for (let rd = seen.length - 1; rd > 0; rd--) if (seen[rd] > best) {
    best = seen[rd]
    result.push({ hq: best, rd })
  }
  widths.set(x, result)
  return result
}

function pairedRuns(x: Context, sites: Server[], seen?: number[]) {
  const { v } = x, { corp, runner } = v
  const { rig, clicks, bank, accessWidth } = nextTurn(v)
  const need = runner.goal - runner.points, bad = corp.badPub ?? 0
  const options = new Map(sites.map(s => [s, seen ? inspect : prizes(x, s)]))
  const program = Number(installedProgram(v))
  const cup = rig.find(f => f.hosted?.length && cardHints[f.id!]?.access?.cost)
  const medium = rig.filter(f => f.id === 'medium').length
  const nerve = rig.filter(f => f.id === 'nerve_agent').length
  const wheel = rig.some(f => f.id === 'the_turning_wheel' && counters(f, 'power') >= 2)
  const conduit = rig.some(f => f.id === 'conduit')
  const wake = rig.some(f => f.id === 'wake_implant_v2a_jrj' && counters(f, 'power') < 3)
  const twin = rig.find(f => f.id === 'the_twinning')
  const limited = [...rig, runner.identity].some(f => {
    const hint = cardHints[f.id!]?.access
    return hint && !hint.server && hint.once
  })
  const central = (s: Server) => s.id === 'hq' || s.id === 'rd'
  const free = [{ clicks: 0, credits: 0 }]
  let best = 0

  function pair(first: Server, last: Server, redirect?: Server, buildup = 1, via = '') {
    const baker = redirect && bakerRoute(x, redirect)
    if (redirect && !baker) return
    const attack = baker?.setup ?? x
    const alt = cardHints[via]?.alternateAccess
    const from = alt && v.servers.find(s => s.id === alt.from)
    const entry = from ? (alt.breach === 'hq' ? { ...from, root: first.root } : from)
      : baker && first === redirect ? baker.site : first
    const finishAt = baker && last === redirect ? baker.site : last
    const pool = breakPool(attack)
    const guard = serverDefense(attack, entry, corp.credits, undefined, pool)
    if (guard.stop) return
    // On a return to Archives the same ice stays rezzed.
    const rezzed = entry.id === finishAt.id
      ? serverDefense(attack, { ...entry, root: [] }, corp.credits).paid : 0
    const left = corp.credits - guard.paid + Math.min(rezzed, guard.paid)
    let start = cross(alt ? [{ clicks: alt.clicks - 1, credits: 0 }] : free, guard, bad, clicks - 1)
    for (let run = 1; run < buildup && start.length; run++) {
      const again = serverDefense(attack, entry, corp.credits, undefined, pool)
      if (again.stop) return
      start = cross(start, again, bad, clicks - 1)
    }
    if (!start.length) return
    const fundsA = publicRunCredits(attack.v, first) - bad
    const fundsB = publicRunCredits(attack.v, last) - bad
    const more = last !== redirect && (last.id === 'hq' || (last.id === 'rd' && (conduit || medium)))
    const shared = (limited || wheel) && central(first) && central(last)
    const cost = cup && (first.id === 'hq' || last.id === 'hq') ? cardHints[cup.id!]!.access!.cost! : 0
    const repeat = last.id === 'hq' ? accessWidth(last, 1, '', 0, true) : 0

    function width(site: Server, runs: number, pay: number, once: boolean, power: number) {
      if (!central(site)) return 1
      const direct = site.id === 'rd' && site !== redirect && !(alt && site === first)
      const grow = direct && conduit
      const bonus = site.id !== 'rd' ? 0 : alt && site === first && threat(v) >= (alt.threat ?? 0)
        ? alt.bonus : Number(wake && first.id === 'hq')
      return accessWidth(site, 1 + bonus + (direct ? (Number(grow) + medium) * (runs - 1) : 0), grow ? 'conduit' : '', pay, false, { once, power })
    }
    function evaluate(a: Price, b: Price, runs: number, pay: number) {
      const spare = clicks - a.clicks - b.clicks
      if (spare < 0) return
      // Only a payment before this breach can charge The Twinning.
      // Split its stock across servers and carry leftovers into later HQ runs.
      const charged = first === redirect || (a.credits > 0 && fundsA > 0)
      const early = counters(twin, 'power') + Number(!!twin && charged)
      const total = early + Number(!!twin && !charged && (last === redirect || (b.credits > 0 && fundsB > 0)))
      const take = central(first) ? Math.min(early, 2) : 0
      for (const p of options.get(first)!) for (const q of options.get(last)!) {
        const remaining = spare - p.clicks - q.clicks
        if (remaining < 0 || p.trash + q.trash > program) continue
        const one = a.credits + p.credits + (first.id === 'hq' ? pay : 0)
        const two = b.credits + q.credits + (last.id === 'hq' ? pay : 0)
        // Installed credits are shared. Central-only credits can't
        // cover a remote, even when the central costs nothing.
        if (Math.max(one - fundsA, two - fundsB, one + two - Math.max(fundsA, fundsB)) > bank[remaining]) continue
        for (const once of shared ? [first, last] : [undefined]) {
          for (let used = central(last) ? 0 : take; used <= take; used++) {
            const depth = width(first, buildup, pay, once !== last, used)
            const count = width(last, runs, pay, once !== first, Math.min(2, total - used))
            const sample = last.id === 'hq' && runs > 1
              ? hqSample(corp.hand.length, count, repeat, runs, Math.max(0, total - used - 2), nerve) : undefined
            if (seen) {
              const rd = Math.min(corp.deck, first.id === 'rd' ? depth : count)
              const hq = sample ? sample.reduce((sum, p, k) => sum + p * k, 0)
                : Math.min(corp.hand.length, first.id === 'hq' ? depth : count)
              seen[rd] = Math.max(seen[rd] ?? 0, hq)
              continue
            }
            const odds = p.tail(depth)
            let win = 0
            if (sample) sample.forEach((chance, k) => { win += chance * combined(odds, q.tail(k), need) })
            else win = combined(odds, q.tail(count), need)
            best = Math.max(best, win)
          }
        }
      }
    }

    let finish = free
    for (let runs = 1; runs <= (more ? clicks - 1 : 1); runs++) {
      const wall = serverDefense(attack, finishAt, left, undefined, pool)
      if (wall.stop) break
      finish = cross(finish, wall, bad, clicks - 1)
      if (!finish.length) break
      for (const a of start) for (const b of finish) {
        evaluate(a, b, runs, 0)
        if (cost) evaluate(a, b, runs, cost)
      }
    }
  }
  const baker = rig.some(f => f.id === 'baker')
  for (const first of sites) for (const last of sites) {
    if (first === last || best >= 1) continue
    pair(first, last)
    if (baker && central(first)) pair(first, last, first)
    if (baker && central(last)) pair(first, last, last)
    if (first.id === 'hq' && rig.some(f => f.id === 'sneakdoor_beta'))
      pair(first, last, undefined, 1, 'sneakdoor_beta')
    if (seen && first.id === 'rd') {
      // The reverse order already covers one HQ run plus repeated
      // Conduit. Allow growth followed by repeated HQ as well.
      if (conduit || medium) for (let n = 2; n <= clicks - 2; n++) pair(first, last, undefined, n)
      for (const f of rig) if (cardHints[f.id!]?.alternateAccess?.breach === 'rd')
        pair(first, last, undefined, 1, f.id)
    }
  }
  return best
}
