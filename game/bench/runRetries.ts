// Look for strategic loops even in games that finish under the decision cap.
// Inspect actual outcomes independently of the policy's own retry memory.
import { decide, type Memory } from '../ai.ts'
import { Match } from '../engine.ts'
import { coversEvents, eventCursor, eventsSince } from '../engine/eventWindow.ts'
import { constructedPairs, library } from '../lists.ts'
import { policyRoll } from '../policyRoll.ts'
import type { Side } from '../types.ts'
import { worlds2026 } from './worlds2026.ts'

const decks = { ...library, ...worlds2026().decks }
const stock = constructedPairs(library), extended = constructedPairs(decks)
const prefix = process.argv[2] ?? 'retries-1212'
const trace = process.env.TRACE === undefined ? undefined : Number(process.env.TRACE)
if (trace !== undefined && (!Number.isInteger(trace) || trace < 0 || trace >= 900))
  throw Error('TRACE must be a deal number from 0 to 899')
const stats = {
  games: 0, decisions: 0, longest: 0, successes: 0, stops: 0, flagged: 0, corpFlagged: 0, corpWins: 0,
  corpTurns: 0, basicCredits: 0, creditsAt14Plus: 0, exhausted: 0,
}

for (let i = 0; i < 900; i++) {
  if (trace !== undefined && trace !== i) continue
  const pairs = i < 450 ? stock : extended
  const [corp, runner] = pairs[(997 * i + 19) % pairs.length]
  const tiers = i < 450 ? { corp: 2, runner: 2 } : { corp: Math.floor(i / 3) % 3, runner: i % 3 }
  const seed = prefix + '-' + i
  const g = new Match(seed, decks[corp], decks[runner])
  const memory: Record<Side, Memory> = { corp: {}, runner: {} }
  type Stops = { server: string; cause: string; turns: number[] }
  const servers = new Map<string, Map<string, Stops>>()
  const repeated = new Set<Stops>()
  let purges = 0, credits = 0
  // Card handles change on install. Only the offline reviewer can
  // compare the physical copies across returns to HQ.
  const installs = new Map<object, { server: string; turn: number; count: number }>()
  const corpStreaks: { turn: number; action: string }[] = []
  let decisions = 0, cursor = eventCursor(g.transcript.project('runner'))
  while (!g.winner) {
    if (++decisions > 4000) throw Error('Possible stall at ' + seed)
    const side = g.actingSeat, v = g.project(side)
    const list = tiers[side] === 2 ? decks[side === 'corp' ? runner : corp].cards : undefined
    const pick = decide(v, tiers[side], memory[side], list, true, policyRoll(seed, v, g.decisionNumber))
    if (trace !== undefined) console.log(v.turn, side, v.phase, v[side].credits, pick.action.label, pick.reason)
    if (side === 'corp' && v.phase === 'action' && pick.action.kind !== 'end-turn') {
      const { kind } = pick.action
      purges = kind === 'purge' ? purges + 1 : 0
      credits = kind === 'credit' && v.corp.credits >= 14 ? credits + 1 : 0
      if (kind === 'credit') stats.basicCredits++
      if (credits) stats.creditsAt14Plus++
      if (purges === 3 || credits === 9) corpStreaks.push({ turn: v.turn, action: kind })
      const site = pick.action.server
      const card = site && kind === 'play' && g.corp.hand.find(t => t.uid === pick.action.card)
      if (site && card) {
        const prev = installs.get(card)
        const count = prev?.server === site && v.turn <= prev.turn + 1 ? prev.count + 1 : 1
        installs.set(card, { server: site, turn: v.turn, count })
        if (count === 3) corpStreaks.push({ turn: v.turn, action: 'reinstall ' + card.id })
      }
    }
    g.apply(side, pick.action.key)
    const transcript = g.transcript.project('runner')
    if (!coversEvents(transcript, cursor)) throw Error('Retry audit missed board events at ' + seed)
    for (const e of eventsSince(transcript, cursor)) {
      if ((e.kind !== 'run' && e.kind !== 'successfulRun') || !e.outcome) continue
      const { server, kind, sourceUid, sourceId } = e.outcome
      if (kind === 'success') {
        stats.successes++
        servers.delete(server)
        continue
      }
      stats.stops++
      const causes = servers.get(server) ?? new Map<string, Stops>()
      servers.set(server, causes)
      const key = sourceUid ?? kind
      const stops: Stops = causes.get(key) ?? { server, cause: sourceId ?? kind, turns: [] }
      causes.set(key, stops)
      stops.turns.push(v.turn)
      if (stops.turns.length >= 3 && v.turn - stops.turns.at(-3)! <= 3) repeated.add(stops)
    }
    cursor = eventCursor(transcript)
  }
  stats.games++
  stats.corpTurns += g.turn
  if (g.winCondition === 'exhaustion') stats.exhausted++
  if (g.winner === 'corp') stats.corpWins++
  stats.decisions += decisions
  stats.longest = Math.max(stats.longest, decisions)
  if (repeated.size) stats.flagged++
  if (corpStreaks.length) stats.corpFlagged++
  if (repeated.size || corpStreaks.length)
    console.log(JSON.stringify({ seed, corp, runner, tiers, repeated: [...repeated], corpStreaks, winner: g.winner }))
}
console.log(JSON.stringify(stats))
