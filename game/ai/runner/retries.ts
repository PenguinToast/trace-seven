import { cards } from '../../catalog.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { fingerprint } from '../shared.ts'
import { runClicks } from './targets.ts'

export type RunBudget = {
  server: string
  via: string
  setup: number
  credits: number
  clicks?: number
  grip: number
  tags: number
  corpCredits: number
  hq: number
}

function tool(f: Face): unknown[] {
  // Reinstalling an equivalent Runner copy need not change the route.
  // Keep the Corp's slots distinct, especially two unknown pieces of ice.
  const slot = cards[f.id!]?.side === 'runner' ? undefined : f.uid
  return [slot, f.id, f.seenId, f.rezzed, f.facedown, f.suppressed, f.strength, f.iceTypes, f.counters,
    f.turnLimits?.map(a => a.used), f.hostedState, f.hosted?.map(tool)]
}

// Compare the approach, including limited tools and live ice, across turns.
// Unrelated draws, log entries and the changing contents of R&D are irrelevant.
function budget(x: Context, s: Server, via: string): RunBudget {
  const { v, m } = x, { runner: r, corp: c } = v
  const playing = via && v.phase === 'action' && cards[via]?.type === 'event'
  const setup = fingerprint([s.marked, s.ice.map(tool), s.root.map(tool), v.rig.map(tool),
    x.roots.filter(f => f.rezzed && !s.root.includes(f)).map(tool), c.scored.map(tool),
    tool(r.identity), tool(c.identity), c.badPub, r.points, c.points, m.bankhar === s.id,
    m.marks, r.hand.filter(f => cards[f.id!]?.type === 'program').map(f => f.id)])
  return {
    server: s.id, via, setup,
    credits: r.credits - (playing ? cards[via].cost ?? 0 : 0),
    clicks: runClicks(v, via), grip: r.hand.length - Number(!!playing),
    tags: r.tags ?? 0, corpCredits: c.credits, hq: c.hand.length,
  }
}

// Keep separate observations when a trade (e.g. clicks for credits) could
// matter. Never combine resources from different attempts into a fictitious one.
function covers(stop: RunBudget, next: RunBudget) {
  return stop.server === next.server && stop.via === next.via && stop.setup === next.setup &&
    stop.credits >= next.credits && (stop.clicks ?? Infinity) >= (next.clicks ?? Infinity) && stop.grip >= next.grip &&
    stop.tags <= next.tags && stop.corpCredits <= next.corpCredits && stop.hq <= next.hq
}

export function repeatsStop(x: Context, s: Server, via: string) {
  const stops = x.m.stoppedRuns
  if (!x.skirmish || x.v.run || !stops?.some(t => t.server === s.id && t.via === via)) return false
  const next = budget(x, s, via)
  return stops.some(t => covers(t, next))
}
