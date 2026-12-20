import { scoreWindow } from './scoreWindow.ts'
import { installPair } from './programs.ts'
import { cards } from '../../catalog.ts'
import { msg, serverName } from '../../engine/messages.ts'
import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { dig } from '../dig.ts'
import { classes, iceEffects, supports } from '../encounters.ts'
import { search } from '../search.ts'
import { counters, has, plan, remote, spec, type Pick } from '../shared.ts'
import { breakerValue } from './cards.ts'
import { accessWidth } from './closing.ts'
import { coreCost } from './core.ts'
import { bindsOnInstall, installOptions, routeTool } from './installEffects.ts'
import { opening, project, setup, type State } from './setup.ts'
import { availableDraws } from './grinder.ts'
import { pointsInReach } from './prizes.ts'
import { recoverStack } from './recycle.ts'
import { run } from './runs.ts'
import { bypassCount, offeredRoutes, suitable, tagDamage } from './targets.ts'

type Route = { site: Server; via: string; known: boolean }
type Goal = Route & { score: number; prize?: number; window?: Pick['window'] }

function routesTo(x: Context, site: Server, known: boolean): Route[] {
  return offeredRoutes(x, site).map(via => ({ site, via, known }))
}

// Reuse the same priced attacks in both the deterministic search and
// the hypothetical branch where a particular missing piece was drawn.
function pursue(x: Context, best: Pick, routes: Route[], estimates: { left: number }, drawn?: Face[]) {
  const start = opening(x)
  // Do not count a first-draw bonus again in a hypothetical hand.
  if (drawn) start.basic = true
  const futureValue = new Map<string, number>()
  if (routes.some(t => !t.known && !remote(t.site)))
    for (const f of x.v.runner.hand) if (f.id && classes[f.id]) futureValue.set(f.uid, breakerValue(x, f.id) / 2)
  const end = drawn ? Math.max(0, estimates.left - 24) : 0
  function value(s: State) {
    if (s.clicks < 1 || estimates.left <= end) return
    // The last unspent piece may be the run event itself.
    const left = drawn?.filter(f => !s.installed.includes(f.uid) && !s.spent.includes(f.uid))
    if (left?.length && (left.length > 1 || !spec(left[0])?.subtypes.includes('run'))) return
    const next = s === start ? x : project(x, s)
    let goal: Goal | undefined
    for (const route of routes) {
      const { site, via, known } = route
      if (left?.length && via !== left[0].id) continue
      if (via && ((cards[via].cost ?? 0) > s.credits || !has(next.v.runner.hand, via))) continue
      if (estimates.left <= end) break
      estimates.left--
      const attack = run(next, next.server(site.id)!, via)
      if (known && !(attack.prize && attack.prize > (best.prize ?? 0))) continue
      const setupCost = s === start ? 0 : Math.max(1, start.clicks - s.clicks) + 0.5 * s.spent.length
      const future = known || remote(site) ? 0 :
        Math.max(0, ...s.installed.map(uid => futureValue.get(uid) ?? 0))
      const score = attack.score - setupCost + future
      if (score > (goal?.score ?? best.score)) goal = { ...route, score, prize: attack.prize, window: attack.window }
    }
    return goal
  }
  const direct = drawn && value(start)
  if (direct) return { goal: direct, path: [direct.via, direct.site.id], sources: [drawn![0].uid] }
  const goals = new Map<State, Goal>()
  const line = search(start, setup(x), s => {
    const goal = value(s)
    if (goal) goals.set(s, goal)
    return goal?.score
  }, !drawn ? 256 : drawn.length === 1 ? 32 : 64)
  if (line) {
    const goal = goals.get(line.state)!
    const sources = line.sources
    const event = drawn && goal.via && x.v.runner.hand.find(f => f.id === goal.via && !sources.includes(f.uid))
    if (event) sources.push(event.uid)
    return { goal, action: line.action, installChoice: line.state.bindings?.[line.action.card!],
      path: [...line.path, goal.via || 'run', goal.site.id], sources }
  }
}

function missingPieces(x: Context, best: Pick, routes: Route[]) {
  const sites = routes.filter(t => !t.via)
  const single = { left: 128 }, joint = { left: 128 }
  function candidate(id: string) {
    const hint = cardHints[id]
    if (coreCost(id)) return false
    if (routeTool(id)) {
      if (has(x.v.rig, id) || has(x.v.runner.hand, id)) return false
      if (bindsOnInstall(id)) return sites.some(({ site }) =>
        site.ice.length && installOptions(x, { id, uid: '' }, site).length)
      return sites.some(({ site }) => site.ice.some(f => !classes[id] || !f.id || supports(id, f)))
    }
    if (sites.every(({ site, known }) => !known && !remote(site))) return false
    if (hint?.refill || hint?.gainClicks || hint?.setCredits || hint?.createEvents) return true
    if (hint?.access && typeof hint.access.cards === 'number') return sites.some(({ site }) => !remote(site))
    return sites.some(({ site }) => (hint?.runIncome?.funding || site.ice.length && bypassCount(x.v, id)) &&
      suitable(x, id, site))
  }
  return dig(x, best, {
    candidate, drawLimit: availableDraws(x),
    feasible(needs, clicks) {
      const events = needs.filter(id => cards[id].subtypes.includes('run')).length
      if (events > 1 || needs.some((id, i) => classes[id] && needs.indexOf(id) !== i)) return false
      return clicks + events + Number(installPair(x.v)) >= needs.length + 1 || needs.some(id => cardHints[id]?.gainClicks) ||
        x.v.runner.hand.some(f => cardHints[f.id!]?.gainClicks) || x.v.rig.some(f => cardHints[f.id!]?.economyAction?.gainClicks)
    },
    evaluate(after, drawn) {
      const estimates = drawn.length > 1 ? joint : single
      if (!estimates.left || !after.v.runner.clicks) return
      const paths = sites.flatMap(({ site, known }) => routesTo(after, site, known))
      const follow = pursue(after, best, paths, estimates, drawn)
      if (follow) return { value: follow.goal.score, path: follow.path, sources: follow.sources }
    },
  })
}

// A missing breaker can unlock repeated multiaccess. Require a visible
// stop and an installed access bonus. Never assign points to unknown
// cards in the pile, or dig for a class already available in hand.
function blockedAccess(x: Context, best: Pick) {
  const { v } = x, r = v.runner
  if (best.prize || r.clicks < 2 || !v.rig.some(f => cardHints[f.id!]?.access)) return best
  const funds = { credits: r.credits, clicks: r.clicks, hand: r.hand.length, runCredits: 0, afterRun: 0 }
  let held = false
  const routes: Route[] = []
  for (const site of v.servers) {
    const count = site.id === 'hq' ? v.corp.hand.length : site.id === 'rd' ? v.corp.deck : 0
    if (count < 2 || !site.ice.length || site.ice.some(f => !f.rezzed) || x.m.reached?.[site.id] ||
        !v.actions.some(a => a.kind === 'run' && a.server === site.id)) continue
    if (accessWidth(x, site, '', funds, true) < 2) continue
    const stops = site.ice.filter(ice =>
      !x.breakers.some(f => supports(f.id!, ice)) && iceEffects(ice, site, v).some(fx => fx?.end))
    if (!stops.length) continue
    if (r.hand.some(f => classes[f.id!] && stops.some(ice => supports(f.id!, ice)))) held = true
    routes.push({ site, via: '', known: false })
  }
  if (held) {
    const line = pursue(x, best, routes, { left: 64 })
    if (line?.action) return {
      action: line.action, ...plan(line.goal.score, 'Several accesses in one breach improve your chance of finding an agenda.'),
      breachServer: line.goal.site.id,
      sequence: line.action === best.action ? undefined : line.path,
    }
  }
  return routes.length && r.clicks >= 3 && r.deck ? missingPieces(x, best, routes) : best
}

// Look for points that the short preparation rules miss. A committed
// scoring remote can justify the same investment on a strong public
// read, but the line must never award points for a facedown card.
export function runnerDiscovery(x: Context, best: Pick): Pick {
  const { v } = x, r = v.runner, need = r.goal - r.points
  if ((best.prize ?? 0) >= need) return best
  best = recoverStack(x, best)
  const initial = best.action
  const routes: Route[] = []
  for (const site of v.servers) {
    const points = pointsInReach(x, site)
    // A known prize earns its face value, so still require a confirmed
    // route. Hidden-remote grades already price stops and missed steals,
    // even when the alternative is an immediate run at the same server.
    if (best.prize && points < need || points && site.ice.some(f => !f.rezzed)) continue
    if (!points) {
      const hidden = remote(site) && site.root.find(f => !f.id && !x.m.checked?.includes(f.uid))
      if (!hidden ||
          (x.agendaProbability(site) < (counters(hidden) ? 0.75 : 0.9) && scoreWindow(x, site).points < 0.6)) continue
    }
    if (!v.actions.some(a => a.kind === 'run' && a.server === site.id)) continue
    routes.push(...routesTo(x, site, points > 0))
  }
  const tags = r.tags ?? 0, identity = v.corp.identity
  // A removal offer is absent when the Runner can't pay yet.
  const tax = identity.suppressed || identity.face ? 0 : cardHints[identity.id!]?.tagRemovalTax ?? 0
  const price = v.actions.find(a => a.kind === 'remove-tag')?.creditCost ?? 2 + tax
  const rescue = tags && tags + Math.max(0, tags * price - r.credits) > r.clicks &&
    tagDamage(x, tags) > Math.min(r.handSize, r.hand.length)
  if (!routes.length && !rescue) return blockedAccess(x, best)
  if (rescue) {
    // When basic income can't fund a full clear, find a better way to
    // pay before spending the bank on the first tag. Leave the actual
    // removal price and one click per tag for the rest of the turn.
    const clear = search(opening(x), setup(x), s => {
      if (s.tags > s.clicks || s.credits < price * s.tags) return
      return 19 + 0.1 * (s.clicks - s.tags) - 0.05 * s.spent.length
    })
    if (clear && clear.value > best.score)
      best = { action: clear.action, ...plan(clear.value, 'Use the last safe window to clear your tags before the Corp can deal damage.'),
        sequence: clear.action === initial ? undefined : [...clear.path, ...Array<string>(clear.state.tags).fill('remove-tag')] }
  }
  if (!routes.length) return best
  const line = pursue(x, best, routes, { left: 128 })
  if (!line?.action) {
    if (rescue || best.prize || r.clicks < 2 || !r.deck) return best
    return missingPieces(x, best, routes)
  }
  const { goal } = line
  const why = (goal.prize ?? 0) >= need
    ? msg('Prepare to steal enough agenda points from {0} to win this turn.', serverName(goal.site.label))
    : msg('Prepare to breach {0} for this objective.', serverName(goal.site.label))
  return { action: line.action, ...plan(goal.score, why), prize: goal.prize, window: goal.window,
    breachServer: goal.site.id, installChoice: line.installChoice,
    sequence: line.action === initial ? undefined : line.path }
}
