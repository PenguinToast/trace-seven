import { cards } from '../../catalog.ts'
import { msg, serverName } from '../../engine/messages.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { dig } from '../dig.ts'
import { activeBreakers, classes, iceEffects, supports } from '../encounters.ts'
import { budget, resources } from '../resources.ts'
import { search, type Budget, type Move } from '../search.ts'
import { counters, has, plan, remote, spec, type Pick } from '../shared.ts'
import { breakerValue } from './cards.ts'
import { accessWidth } from './closing.ts'
import { coreCost } from './core.ts'
import { basicCards } from './draw.ts'
import { availableDraws } from './grinder.ts'
import { pointsInReach } from './prizes.ts'
import { run } from './runs.ts'
import { bypassCount, suitable, tagDamage } from './targets.ts'

type State = Budget & {
  spent: string[]
  installed: string[]
  activations: Record<string, number>
  memory: number
  tags: number
  basic?: boolean
}

// Only active, offered abilities can supply resources. Counter pools
// belong to a physical copy, even if two abilities share the same name.
function payout(action: Action, f: Face, deck: number): Move<State> | undefined {
  const label = f.id!, hint = cardHints[label], cash = counters(f, 'credit')
  const clear = typeof hint?.clearTag === 'object' && (action.abilityMode === 'remove-tag' || action.abilityMode === 'extra-clicks')
    ? hint.clearTag : undefined
  const power = hint?.powerIncome
  const ability = hint?.economyAction
  if ((!ability && !clear && !power) || ability?.mode && ability.mode !== action.abilityMode) return
  const rate = ability?.credits ?? clear?.credits ?? power?.gain ?? 0
  const clicks = action.clickCost ?? ability?.clicks ?? Number(!power)
  const limit = power ? counters(f, 'power') : !ability?.repeat ? 1 :
    ability.fromCounters ? Math.ceil(cash / rate) : Infinity
  return { action, label, source: limit === 1 ? f.uid : undefined, step(s) {
    const used = s.activations[f.uid] ?? 0
    if (used >= limit || clicks > s.clicks) return
    const n = Math.min(ability?.draw ?? 0, deck - s.drawn)
    const stored = cash + (ability?.storesOnInstall ?? 0) * s.installed.length
    const credits = ability?.fromCounters ? Math.min(rate, stored - rate * used) :
      ability?.takeAll ? rate + stored : rate
    const leaves = clear || ability?.trash || ability?.fromCounters && stored <= rate * (used + 1)
    return { ...s, credits: s.credits + credits, clicks: s.clicks + (clear?.clicks ?? (ability?.gainClicks ?? 0) - clicks),
      drawn: s.drawn + n, grip: s.grip + n, tags: Math.max(0, s.tags - Number(!!clear)),
      spent: leaves ? [...s.spent, f.uid].sort() : s.spent,
      activations: limit > 1 && limit < Infinity ? { ...s.activations, [f.uid]: used + 1 } : s.activations }
  } }
}

function setup(x: Context) {
  const { v } = x, r = v.runner
  const deck = Math.min(r.deck, availableDraws(x))
  const moves: Move<State>[] = resources<State>(x).map(move => ({ ...move, step(s: State) {
    const next = move.step(s)
    if (!next || !move.source) return next
    const overflow = Math.max(0, next.drawn - deck)
    return { ...next, drawn: next.drawn - overflow, grip: next.grip - overflow,
      spent: [...next.spent, move.source].sort() }
  } }))
  for (const action of v.actions) {
    if (action.kind === 'draw') {
      const first = basicCards(x, 1)
      moves.push({ action, label: 'draw', step(s) {
        const n = Math.min(s.basic ? 1 : first, deck - s.drawn)
        if (n) return { ...s, clicks: s.clicks - 1, basic: true, grip: s.grip + n, drawn: s.drawn + n }
      } })
    }
    if (action.kind !== 'ability' || action.secondary) continue
    const f = x.face(action.card)
    const move = f?.id && payout(action, f, deck)
    if (move) moves.push(move)
  }
  for (const f of r.hand) {
    const id = f.id!, card = spec(f)
    if (card?.cost == null || coreCost(id) || !(classes[id] ||
        cardHints[id]?.access && (card.type === 'hardware' || card.type === 'program'))) continue
    if (card.unique && has(v.rig, id)) continue
    const action = v.actions.find(a => a.kind === 'play' && a.card === f.uid && !a.secondary)
    if (!action && (card.cost <= r.credits || cardHints[id]?.conditionalPlay) || action?.playWarningMessage) continue
    const price = action?.installCost ?? action?.creditCost ?? card.cost
    moves.push({ label: id, action, source: f.uid, step(s) {
      const memory = s.memory + (card.memory ?? 0)
      if (memory > (r.maxMemory ?? 4) || card.unique && s.installed.some(uid => x.face(uid)?.id === id)) return
      // The first install may consume a discount. Never use it twice.
      const cost = s.installed.length ? Math.max(price, card.cost!) : price
      return { ...s, credits: s.credits - cost, clicks: s.clicks - (action?.clickCost ?? 1), memory,
        grip: s.grip - 1, installed: [...s.installed, f.uid].sort() }
    } })
  }
  return moves
}

function project(x: Context, s: State): Context {
  const { v } = x, r = v.runner
  const hand = r.hand.filter(f => !s.spent.includes(f.uid) && !s.installed.includes(f.uid))
  // An unseen draw is a damage buffer. It cannot become a guessed
  // breaker or event. Re-plan on the actual hand after every action.
  while (hand.length < s.grip) hand.push({ uid: '' })
  const rig = v.rig.filter(f => !s.spent.includes(f.uid)).concat(s.installed.map(uid => x.face(uid)!))
  const runner = { ...r, hand, credits: s.credits, clicks: s.clicks, tags: s.tags,
    deck: r.deck - s.drawn, memory: s.memory }
  const next = { ...v, rig, runner }
  return { ...x, v: next, breakers: activeBreakers(next) }
}

type Route = { site: Server; via: string; known: boolean }
type Goal = Route & { score: number; prize?: number }

function opening(x: Context): State {
  const r = x.v.runner
  return { ...budget(x), spent: [], installed: [], activations: {}, memory: r.memory ?? 0, tags: r.tags ?? 0 }
}

function routesTo(x: Context, site: Server, known: boolean): Route[] {
  const events = x.v.actions.flatMap(a => a.kind === 'play' && !a.secondary && a.id &&
    cards[a.id].subtypes.includes('run') && !a.playWarningMessage && !coreCost(a.id) &&
    (!a.runTargets || a.runTargets.includes(site.id)) && suitable(x, a.id, site) ? [a.id] : [])
  return Array.from(new Set(['', ...events]), via => ({ site, via, known }))
}

// Reuse the same priced attacks in both the deterministic search and
// the hypothetical branch where a particular missing piece was drawn.
function pursue(x: Context, best: Pick, routes: Route[], estimates: { left: number }, draw?: Face) {
  const start = opening(x)
  // Do not count a first-draw bonus again in a hypothetical hand.
  if (draw) start.basic = true
  const futureValue = new Map<string, number>()
  if (routes.some(t => !t.known && !remote(t.site)))
    for (const f of x.v.runner.hand) if (f.id && classes[f.id]) futureValue.set(f.uid, breakerValue(x, f.id) / 2)
  const end = draw ? Math.max(0, estimates.left - 24) : 0
  function value(s: State) {
    if (s.clicks < 1 || estimates.left <= end) return
    const used = !draw || s.installed.includes(draw.uid) || s.spent.includes(draw.uid)
    if (!used && !spec(draw)?.subtypes.includes('run')) return
    const next = s === start ? x : project(x, s)
    let goal: Goal | undefined
    for (const route of routes) {
      const { site, via, known } = route
      if (!used && via !== draw?.id) continue
      if (via && ((cards[via].cost ?? 0) > s.credits || !has(next.v.runner.hand, via))) continue
      if (estimates.left <= end) break
      estimates.left--
      const attack = run(next, site, via)
      if (known && !(attack.prize && attack.prize > (best.prize ?? 0))) continue
      const setupCost = s === start ? 0 : Math.max(1, start.clicks - s.clicks) + 0.5 * s.spent.length
      const future = known ? 0 : remote(site) ? -2 :
        Math.max(0, ...s.installed.map(uid => futureValue.get(uid) ?? 0))
      const score = attack.score - setupCost + future
      if (score > (goal?.score ?? best.score)) goal = { ...route, score, prize: attack.prize }
    }
    return goal
  }
  const direct = draw && value(start)
  if (direct) return { goal: direct, path: [direct.via, direct.site.id] }
  const goals = new Map<State, Goal>()
  const line = search(start, setup(x), s => {
    const goal = value(s)
    if (goal) goals.set(s, goal)
    return goal?.score
  }, draw ? 32 : 256)
  if (line) {
    const goal = goals.get(line.state)!
    return { goal, action: line.action, path: [...line.path, goal.via || 'run', goal.site.id] }
  }
}

function missingPiece(x: Context, best: Pick, routes: Route[]) {
  // A multi-card draw may be truncated, changing the hit probability.
  if (availableDraws(x) < x.v.runner.deck) return best
  const sites = routes.filter(t => !t.via)
  const estimates = { left: 128 }
  return dig(x, best, id => {
    const hint = cardHints[id]
    if (coreCost(id)) return false
    if (classes[id])
      return !has(x.v.rig, id) && !has(x.v.runner.hand, id) &&
        sites.some(({ site }) => site.ice.some(f => supports(id, f)))
    if (sites.every(({ site, known }) => !known && !remote(site))) return false
    if (hint?.refill || hint?.gainClicks) return true
    if (hint?.access && typeof hint.access.cards === 'number') return sites.some(({ site }) => !remote(site))
    return sites.some(({ site }) => (hint?.runIncome?.funding || site.ice.length && bypassCount(x.v, id)) &&
      suitable(x, id, site))
  }, (after, draw) => {
    if (!estimates.left || !after.v.runner.clicks) return
    const paths = sites.flatMap(({ site, known }) => routesTo(after, site, known))
    const follow = pursue(after, best, paths, estimates, draw)
    if (follow) return { value: follow.goal.score, path: follow.path }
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
      sequence: line.action === best.action ? undefined : line.path,
    }
  }
  return routes.length && r.clicks >= 3 && r.deck ? missingPiece(x, best, routes) : best
}

// Look for points that the short preparation rules miss. A committed
// scoring remote can justify the same investment on a strong public
// read, but the line must never award points for a facedown card.
export function runnerDiscovery(x: Context, best: Pick): Pick {
  const { v } = x, r = v.runner, need = r.goal - r.points
  if ((best.prize ?? 0) >= need) return best
  const initial = best.action
  const routes: Route[] = []
  for (const site of v.servers) {
    const points = pointsInReach(x, site)
    if (best.prize && points < need || site.ice.some(f => !f.rezzed)) continue
    if (!points) {
      const hidden = remote(site) && site.root.find(f => !f.id && !x.m.checked?.includes(f.uid))
      if (!hidden || initial.kind === 'run' && initial.server === site.id ||
          x.agendaProbability(site) < (counters(hidden) ? 0.75 : 0.9)) continue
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
    return missingPiece(x, best, routes)
  }
  const { goal } = line
  const why = (goal.prize ?? 0) >= need
    ? msg('Prepare to steal enough agenda points from {0} to win this turn.', serverName(goal.site.label))
    : msg('Prepare to breach {0} for this objective.', serverName(goal.site.label))
  return { action: line.action, ...plan(goal.score, why), prize: goal.prize,
    sequence: line.action === initial ? undefined : line.path }
}
