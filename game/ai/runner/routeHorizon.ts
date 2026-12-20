import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { startIncome } from '../corp/turnAssets.ts'
import { matches } from '../dig.ts'
import { drawOdds } from '../drawOdds.ts'
import { counters, plan, remote, type InstallChoice, type Pick } from '../shared.ts'
import { accessWidth } from './closing.ts'
import { installExtra, installOptions, projectInstall } from './installEffects.ts'
import type { Answer, Preparations } from './rigHorizon.ts'
import { routeOdds, type RouteOdds } from './runs.ts'
import { scoreWindow } from './scoreWindow.ts'

type Tool = Answer & { face: Face; choice?: InstallChoice; age: number }
type Build = { tools: Tool[]; price: number; costs: RouteOdds['costs']; later?: Record<string, RouteOdds['costs']> }

// Reuse the same distribution for a range of bank balances. The
// unknown layers and the Corp's rez money are shared across the run.
// No credit for a tool that gets past one wall but never opens the site.
function builds(x: Context, site: Server, tools: Answer[], maxBank: number) {
  const { v } = x, r = v.runner
  const current = routeOdds({ ...x, v: { ...v, runner: { ...r, clicks: 4, credits: maxBank } } }, site, '', 6)
  if (!current) return []
  const builds: Build[] = [{ tools: [], price: 0, costs: current.costs }]
  if (current.steal >= 0.99) return builds
  const weight = (t: Answer) => t.gaps.reduce((n, g) =>
    n + (g.site === site.id ? g.weight / (1 + 0.1 * g.cost) : 0), 0)
  const choices: Tool[][] = []
  for (const t of tools.filter(t => (t.directed || weight(t)) && t.cost <= maxBank)
    .sort((a, b) => Number(!!b.held) - Number(!!a.held) || weight(b) - weight(a))) {
    const face = t.held ?? { uid: '?' + t.id, id: t.id }
    const variants = installOptions(x, face, site).slice(0, 4)
      .filter(choice => t.cost + installExtra(face, choice) <= maxBank)
      .map(choice => ({ ...t, face, choice, age: 0 }))
    if (variants.length) choices.push(variants)
    if (choices.length === 4) break
  }
  // Bind the target before sampling unknown ice. For pairs price
  // only the first setting per tool, avoiding a cross product.
  const sets = choices.flatMap(t => t.map(f => [f]))
  for (const [i, [a]] of choices.entries()) for (const [b] of choices.slice(i + 1)) sets.push([a, b])
  for (const f of choices.flat()) if (f.held && f.cost <= r.credits && f.choice?.card && cardHints[f.id]?.virus?.growth) {
    for (const age of [1, 2]) sets.push([{ ...f, age }])
  }
  for (const tools of sets) {
    const memory = (r.memory ?? 0) + tools.reduce((n, t) => n + (cards[t.id].memory ?? 0), 0)
    if (memory > (r.maxMemory ?? 4)) continue
    // An install discount may only apply once.
    const price = tools.reduce((n, t, i) => n + installExtra(t.face, t.choice) +
      (i ? Math.max(t.cost, cards[t.id].cost ?? 0) : t.cost), 0)
    if (price > maxBank) continue
    const hand = r.hand.filter(f => !tools.some(t => t.held === f))
    let next: Context = { ...x, v: { ...v, runner: { ...r, hand, memory, clicks: 4, credits: maxBank - price } } }
    for (const t of tools) next = projectInstall(next, t.face, t.choice, t.age)
    const target = next.server(site.id)!
    const odds = routeOdds(next, target, '', 6)
    // An install made now loses its temporary strength before a later
    // run. A second tool may still be installed on the turn of the run.
    let later: Build['later']
    if (next.installBoost) for (const { held } of tools) {
      if (!held || !next.installBoost[held.uid]) continue
      const after = { ...next, installBoost: { ...next.installBoost, [held.uid]: 0 } }
      later ??= {}
      later[held.uid] = routeOdds(after, target, '', 6)?.costs ?? []
    }
    if (odds?.steal || later) builds.push({ tools, price, costs: odds?.costs ?? [], later })
  }
  return builds
}

function reach(kit: Build, bank: number, clicks: number, rate: number, priorInstall?: string) {
  let mass = 0, needed = 0
  const costs = priorInstall ? kit.later?.[priorInstall] ?? kit.costs : kit.costs
  for (const path of costs) {
    const cost = path.cash + kit.price
    if (path.clicks > Math.min(4, clicks) || cost > bank + rate * (clicks - path.clicks)) continue
    mass += path.weight
    needed = Math.max(needed, cost)
  }
  return { mass, needed }
}

// Work backwards from a paid breach. An empty fortified remote is
// still worth preparing for. The *current* prize and score-denial value
// can expire, but the rig and bank will threaten the next install too.
export function routeHorizon(x: Context, best: Pick, tools: Answer[], pool: Record<string, number>,
    limit: number, choices: Preparations, perTurn: number) {
  const { v } = x, r = v.runner
  if (best.score >= 8 || !choices.length) return best
  // A single guard is already covered by the marginal estimate. Only
  // price an extra line for an offered install with a specific effect.
  const directed = tools.filter(t => t.directed && t.held && choices.some(c => c.install === t.held!.uid))
  if (!directed.length && !v.servers.some(s => s.ice.length >= 2)) return best
  // Only repeat a payout that is offered, click efficient and inexhaustible.
  let rate = 1
  for (const { option, s } of choices) {
    const h = cardHints[option.action.id!]?.economyAction
    if (option.action.kind === 'ability' && h?.repeat && !h.trash && !h.fromCounters &&
        !s.drawn && s.clicks === r.clicks - 1) rate = Math.max(rate, s.credits - r.credits)
  }
  const payouts = [0, 1, 2].map(turn => v.rig.reduce((n, f) => {
    const h = cardHints[f.id!]
    if (f.suppressed || f.facedown || !h?.startPayout) return n
    return n + Math.min(turn * h.startPayout, counters(f, 'credit'))
  }, 0))
  const maxBank = payouts[2] + Math.max(...choices.map(({ s }) => s.credits + rate * (s.clicks + 2 * perTurn)))
  const budget = { credits: maxBank, clicks: 3, hand: r.hand.length, runCredits: 0, afterRun: 0 }
  for (const site of v.servers) {
    if (!site.ice.length || site.id === 'archives') continue
    const single = site.ice.length === 1
    if (single && (!remote(site) || !directed.length)) continue
    // To stage a card next turn the Corp can install and take two
    // credits. Plan against that defense on a vacant scoring server.
    const staged = remote(site) && !site.root.length
    const income = staged && site.ice.some(f => !f.rezzed)
      ? 2 + startIncome({ ...x, v: { ...v, active: 'corp' } }) : 0
    const next = income ? { ...x, v: { ...v, corp: { ...v.corp, credits: v.corp.credits + income } } } : x
    const kits = builds(next, site, single ? directed : tools, maxBank)
    if (!kits.length) continue
    let now = reach(kits[0], r.credits, 4, 0).mass
    // A poorer Runner may lose fewer credits or use a click break.
    // Don't bank for a priced route if the live rig can already pay
    // by another method.
    if (now < 0.98 && kits[0].costs.some(t => t.cash > r.credits)) {
      const full = { ...next, v: { ...next.v, runner: { ...r, clicks: 4 } } }
      now = Math.max(now, routeOdds(full, site, '', 6)?.steal ?? 0)
    }
    if (now >= 0.98) continue
    const window = scoreWindow(x, site)
    const weight = remote(site) ? 1.1 : Math.min(1.2, 0.6 + accessWidth(x, site, '', budget, true) * 0.2)
    for (const { move, option, s, install, tutor } of choices) {
      if (single && !install) continue
      const money = !tutor && !install && !s.drawn
      const candidates = kits.flatMap(kit => {
        const first = install ? kit.tools.find(t => t.held?.uid === install) : undefined
        if (install && (!first || installExtra(first.face, first.choice) > s.credits)) return []
        // Credit growth only to the copy installed by this very click.
        if (kit.tools.some(t => t.age && t !== first)) return []
        const missing = kit.tools.filter(t => !t.held)
        const fetch = tutor && missing.find(t => matches(t.id, tutor))
        if (tutor && !fetch || s.drawn && !missing.length || money && missing.length) return []
        const needs = missing.filter(t => t !== fetch).map(t => t.id)
        return [{ kit, needs, fetch, first }]
      })
      if (!candidates.length) continue
      for (let turn = staged ? 1 : 0; turn <= 2; turn++) {
        const clicks = s.clicks + perTurn * turn
        const priority = turn ? weight * (1 - window.wins) : weight + 0.5 * window.ready
        const extra = candidates.some(c => c.needs.length) ? Math.min(4, limit - s.drawn, clicks - 1) : 0
        for (let n = 0; n <= extra; n++) {
          const draws = s.drawn + n
          const hits = []
          for (const { kit, needs, fetch, first } of candidates) {
            if (first?.age && first.age !== turn) continue
            if (needs.length > draws || n && !needs.length) continue
            const spare = clicks - n - kit.tools.length + Number(!!install)
            const bank = (install ? r.credits : s.credits) + payouts[turn]
            const paid = reach(kit, bank, spare, rate, turn ? install : undefined)
            const before = money ? reach(kit, r.credits + payouts[turn], 4, 0).mass :
              reach(kits[0], bank, spare, rate).mass
            const gain = paid.mass - Math.max(now, before)
            if (gain <= 0) continue
            const effort = n + kit.tools.length + Math.max(0, paid.needed - bank) / rate
            const value = gain * priority / (1 + 0.1 * effort + 0.15 * turn)
            hits.push({ kit, fetch, needs, value, paid, first })
          }
          if (!hits.length) continue
          // Commit to a tutor target before observing any random cards.
          hits.sort((a, b) => b.value - a.value)
          const hit = hits[0]
          const outcomes = tutor || install ? hits.filter(h => h.fetch?.id === hit.fetch?.id &&
            h.first?.choice === hit.first?.choice) : hits
          const odds = draws ? drawOdds(pool, r.deck, draws, [], outcomes, 0) : undefined
          const value = odds?.score ?? hit.value
          const score = Math.min(money ? 6.4 : 7.8,
            Math.max(option.score, s.drawn ? 3.2 : 2.5) + value * (money ? 3.2 : 6))
          if (!value || score <= best.score) continue
          const ids = hit.kit.tools.map(t => t.id)
          const reason = tutor ? 'Search for a useful card.' : s.drawn ? 'Look for income or a missing icebreaker.' :
            install ? 'Cover an ice type your rig is missing.' : 'Fund the next install or run with fewer clicks.'
          best = { ...plan(score, reason), action: option.action, tutor: hit.fetch?.id, nextTurn: turn > 0,
            installChoice: hit.first?.choice,
            sequence: [move.label, ...(n ? ['draw ' + n] : []), ...hit.needs.map(id => 'if ' + id), site.id],
            coverage: { server: site.id, reach: hit.paid.mass, turn, bank: hit.paid.needed, tools: ids,
              draws, probability: odds?.probability ?? 1 } }
        }
      }
    }
  }
  return best
}
