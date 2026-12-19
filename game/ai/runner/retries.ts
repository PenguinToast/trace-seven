import { coversEvents, eventCursor, eventsSince, type EventCursor } from '../../engine/eventWindow.ts'
import { cards } from '../../catalog.ts'
import type { Face, Server, View } from '../../types.ts'
import type { Context } from '../context.ts'
import { iceClicks } from '../encounters.ts'
import type { Memory } from '../memory.ts'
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

export type RunAttempt = { budget: RunBudget; cursor: EventCursor; started?: boolean }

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

export function rememberAttempt(x: Context, s: Server, via: string | undefined, m: Memory) {
  const cursor = eventCursor(x.v)
  if ((cursor.eventCount ?? cursor.logCount) !== undefined)
    m.attempt = { budget: budget(x, s, via ?? ''), cursor }
}

// Read the actual outcome even if the whole run finished between decisions.
// A turn-wide success flag cannot tell which attempt succeeded. If we miss
// part of the transcript, or a redirect, nested run or bid makes attribution
// uncertain, leave the route open.
export function observeAttempt(v: View, m: Memory) {
  const attempt = m.attempt!
  delete m.attempt
  const { cursor, budget: start } = attempt
  if (!cursor || !coversEvents(v, cursor)) return
  for (const e of eventsSince(v, cursor)) {
    if (e.kind === 'psi' || e.kind === 'trace') return
    if (e.kind !== 'run' && e.kind !== 'successfulRun') continue
    if (e.kind === 'run' && e.redirect) return
    if (e.kind === 'run' && e.start) {
      if (attempt.started || e.start.server !== start.server || (e.start.sourceId ?? '') !== start.via) return
      attempt.started = true
    }
    const result = e.outcome
    if (!result) continue
    if (!attempt.started || result.server !== start.server) return
    const stops = m.stoppedRuns ?? []
    if (result.kind === 'success') {
      // A better-funded success doesn't prove the cheaper run would work.
      if (stops.length) m.stoppedRuns = stops.filter(t => !covers(t, start))
    } else {
      // Starting earlier doesn't replenish the pool. If the Runner ran
      // out of money at ice without spending a spare click, only count
      // extra clicks when the ice could take them as payment.
      const site = v.servers.find(s => s.id === start.server)
      if (result.kind === 'ice' && !v.runner.credits && v.runner.clicks === start.clicks &&
          site?.ice.every(f => f.rezzed && !iceClicks(f) &&
            !f.subs?.some(row => row.subEffect?.end === 'unless')))
        delete start.clicks
      m.stoppedRuns = [...stops.filter(t => !covers(start, t)).slice(-7), start]
    }
    return
  }
  if (v.run || (!attempt.started && v.phase !== 'action' && v.active === 'runner')) {
    attempt.cursor = eventCursor(v)
    m.attempt = attempt
  }
}
