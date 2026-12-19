import { cardHints } from '../../registry.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { iceEffects, iceFee } from '../encounters.ts'
import { counters, has, isAgenda, left, plan, type Plan, remote, skip, spec } from '../shared.ts'
import { canDefer, canPayForIce, iceThreat, losesStop, tagLayer, tagStop } from './defense.ts'
import { defaultServer } from './scoring.ts'
import { cashGain, startIncome } from './turnAssets.ts'

function reserveDuringRun(x: Context, a: Action, f: Face) {
  const { v } = x, { corp: c, runner: r } = v
  const site = x.server(v.run?.server)
  if (!site || a.kind !== 'rez' || !site.ice.includes(f)) return
  const after = c.credits - (a.creditCost ?? iceFee(x, f, site))
  if (after === c.credits || !canDefer(x, f, site, after)) return
  const bypass = cardHints[v.runSource?.id ?? '']?.bypassDuringRun
  const inner = site.ice.slice(bypass === 'innermost' ? 1 : 0, site.ice.indexOf(f))
  if (bypass !== 'firstEncounter' && losesStop(x, site, inner, c.credits, after)) return skip
  // A cheap diversion shouldn't strand an agenda in another server.
  if (r.clicks && v.servers.some(s => s !== site && s.root.some(isAgenda) &&
      losesStop(x, s, s.ice, c.credits, after))) return skip
}

// Budget for a likely rez and one turn of advancements. Passive
// payments due next turn can buy advances but cannot rez ice tonight.
function outlook(x: Context) {
  const { v } = x, { corp: c } = v
  let fee = 0
  const consider = (f: Face, s: Server) => {
    if (f.rezzed || !canPayForIce(x, f)) return
    const price = iceFee(x, f, s)
    if (price > fee && iceEffects(f, s, v).some(row => row?.end === 'run' || row?.noSteal) &&
        iceThreat(x, f, s) >= 3) fee = price
  }
  for (const s of v.servers) {
    if (s.id === 'archives' || remote(s) && s.root.some(t => spec(t).type === 'asset')) continue
    for (const ice of s.ice) consider(ice, s)
  }
  for (const f of c.hand) if (spec(f).type === 'ice') consider(f, x.server('rd') ?? defaultServer)
  const advances = Math.min(3, Math.max(0, ...c.hand.filter(isAgenda).map(f => left(f))))
  return { fee, reserve: fee + Math.max(0, advances - startIncome(x)) }
}

const states = new WeakMap<Context, ReturnType<typeof outlook>>()

export function fundedDefense(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, { corp: c, runner: r } = v
  if (x.easy || !f) return
  if (v.run) return reserveDuringRun(x, a, f)
  if (v.active !== 'corp' || v.phase !== 'action' || a.secondary || a.earlyAnswer || x.roots.some(isAgenda)) return
  const mine = cardHints[f.id!]?.economyAction
  if (a.kind !== 'play' && !(mine && (a.kind === 'rez' || a.kind === 'ability'))) return
  if (a.kind === 'play' && tagLayer(f)) {
    const s = x.server(a.server) ?? defaultServer
    if (!tagStop(x, s, c.credits) && ((r.tags ?? 0) >= 2 || s.ice.some(tagLayer))) return skip
  }
  const gain = a.kind === 'play' ? cashGain(x, a, f) : 0
  if (!mine && gain < 3 && !cardHints[f.id!]?.deferredIncome) return
  let state = states.get(x)
  if (!state) { state = outlook(x); states.set(x, state) }
  const { fee, reserve } = state
  if (fee && c.credits < reserve) {
    if (mine && a.kind !== 'play' && c.clicks >= mine.clicks) {
      const price = a.kind === 'rez' ? a.creditCost ?? spec(f).cost ?? 0 : 0
      const uses = Math.floor(c.clicks / mine.clicks)
      const gross = uses * mine.credits
      const take = f.rezzed && mine.fromCounters ? Math.min(gross, counters(f, 'credit')) : gross
      if (take - price > uses * mine.clicks)
        return plan(12, 'Use this card to get more out of each click.')
    }
    if (gain >= 3)
      return plan(c.credits < fee ? 19 : 11, 'Use this operation to fund ice and advancements.')
    if (a.server === 'new' && !has(x.roots, f.id!) && (mine || cardHints[f.id!]?.deferredIncome))
      return plan(9, 'An economy asset turns this remote into a source of credits.')
  }
}
