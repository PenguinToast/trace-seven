import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { contingencies, search } from '../search.ts'
import { has, plan, type Pick } from '../shared.ts'
import { icePool, rezScenarios } from './ice.ts'
import { run } from './runs.ts'
import { opening, project, setup } from './setup.ts'
import { bypassCount, offeredRoutes, runClicks } from './targets.ts'

type Attack = { server: string; via: string; path: string[]; score: number }

// Search for a use of the opening. An income action, install or refill
// may change the best attack. Only consider events we could already
// play, and don't spend the same copy to set up the route.
function continuation(x: Context, site: Server, routes: string[], deeper: boolean) {
  // This branch assumes the Corp cannot rez the omitted guard. Keep
  // that site consistent in both lookups, including after hosted installs.
  const lookup = x.server
  x = { ...x, v: { ...x.v, servers: x.v.servers.map(s => s.id === site.id ? site : s) },
    server: id => id === site.id ? site : lookup(id) }
  let best: Attack | undefined
  function consider(next: Context, cost: number) {
    let bestHere: Attack | undefined
    for (const via of routes) {
      if (runClicks(next.v, via) < 0 || via &&
          (!has(next.v.runner.hand, via) || (cards[via].cost ?? 0) > next.v.runner.credits)) continue
      const score = run(next, next.server(site.id)!, via).score - cost
      if (score > (bestHere?.score ?? 0))
        bestHere = { server: site.id, via, path: [via || 'run ' + site.id], score }
    }
    return bestHere
  }
  best = consider(x, 0)
  if (!deeper || x.v.runner.clicks < 2) return best
  const start = opening(x)
  const line = search(start, setup(x), s => {
    if (!s.clicks || s.tags) return
    const cost = start.clicks - s.clicks + 0.5 * s.spent.length
    const choice = consider(project(x, s), cost)
    if (choice && choice.score > (best?.score ?? 0)) {
      best = choice
      return choice.score
    }
  }, 12)
  if (line && best) best.path = [...line.path, ...best.path]
  return best
}

// Estimate the value of information and credit denial from a probe.
// The first rez is an observation. Which guard protects another server
// is *still hidden*. Average those possibilities before choosing the
// continuation. Never optimize against a sampled hidden assignment.
export function rezPressure(x: Context, best: Pick) {
  const { v, m } = x, r = v.runner, cash = v.corp.credits
  if (!x.opponent?.list || r.clicks < 2 || !cash || r.tags || best.prize ||
      best.sequence || best.score >= 16 || m.blockOuter) return best
  const sites = v.servers.filter(s => s.ice.filter(f => !f.rezzed).length === 1)
  if (sites.length < 2) return best
  const pool = icePool(x)
  const total = [...pool.values()].reduce((sum, n) => sum + n, 0)
  const guards = sites.map(site => {
    const layer = site.ice.find(f => !f.rezzed)!
    const basic = v.actions.find(a => a.kind === 'run' && a.server === site.id && !a.secondary)
    const routes = offeredRoutes(x, site).filter(via => {
      if (!via) return !!basic
      const h = cardHints[via]
      return !bypassCount(v, via) && !h?.firstAction && !cards[via].subtypes.includes('priority') &&
        h?.maxIceRezzes !== 0 && !h?.bypassDuringRun && !h?.iceRezModifier && !h?.increaseRunRez
    })
    return { site, layer, basic, routes, free: { ...site, ice: site.ice.filter(f => f !== layer) },
      prints: rezScenarios(x, site, layer, pool) }
  })
  let pick = best
  for (const from of guards) {
    const action = from.basic
    if (!action || from.free.ice.length || m.runs?.[from.site.id] || action.creditCost ||
        (action.clickCost ?? 1) > 1) continue
    const stops = from.prints.filter(p => p.plain && p.fee).sort((a, b) => a.id.localeCompare(b.id))
    if (!stops.length) continue
    const direct = run(x, from.site).score
    if (!from.layer.seenId && direct < 0) continue
    const fallback = Math.max(0, direct)
    const decline = run(x, from.free)
    if (decline.score <= 0) continue
    const outcomes = stops.map(observation => ({ observation,
      probability: observation.hidden ? observation.n / total : 1 }))
    const attacks = new Map<string, Attack | undefined>()
    const forecast = contingencies(outcomes, a => {
      const remaining = cash - a.fee
      const next = { ...x, m: { ...m, runs: { ...m.runs, [from.site.id]: 1 },
        usedTools: [...m.usedTools ?? [], r.identity.uid] },
        v: { ...v, runner: { ...r, clicks: r.clicks - 1 }, corp: { ...v.corp, credits: remaining } } }
      let response: { choice: { attack: Attack; opens: number }; value: number } | undefined
      for (const to of guards) {
        if (to === from || !to.routes.length) continue
        let opens = 0
        for (const b of to.prints) {
          if (!b.closed || b.later <= remaining) continue
          const shared = a.hidden && b.hidden
          const copies = b.n - Number(shared && a.id === b.id)
          if (copies > 0) opens += b.hidden ? copies / (total - Number(shared)) : 1
        }
        if (!opens) continue
        // Reuse the same priced attacks for equivalent budgets. Spend
        // the larger search budget only on plausible openings.
        const deeper = opens >= 0.25 && r.clicks >= 3
        const key = [to.site.id, remaining, deeper].join('/')
        if (!attacks.has(key)) attacks.set(key, continuation(next, to.free, to.routes, deeper))
        const attack = attacks.get(key)
        if (!attack) continue
        // The Corp can decline. Favor the worse branch over the
        // optimistic outcome. One click was spent tying up Corp funds.
        const paid = attack.score - 1 + 0.25 * a.fee
        const pressure = 0.6 * Math.min(decline.score, paid) + 0.4 * paid
        const value = fallback + opens * (pressure - fallback)
        if (value > (response?.value ?? fallback)) response = { choice: { attack, opens }, value }
      }
      return response
    }, fallback)
    if (!forecast.branches.length || forecast.value <= pick.score) continue
    let probability = 0
    const branches = forecast.branches.sort((a, b) => b.probability - a.probability)
    for (const branch of branches) probability += branch.probability * branch.choice.opens
    const { server, via, path } = branches[0].choice.attack
    pick = { ...plan(forecast.value, decline.reason), action,
      sequence: ['run ' + from.site.id, 'if rezzed', ...path],
      pressure: { server, via, probability },
      contingent: branches.map(b => ({ observation: b.observation.id, probability: b.probability,
        path: b.choice.attack.path })) }
  }
  return pick
}
