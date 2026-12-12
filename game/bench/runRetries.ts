// Look for strategic loops even in games that finish under the decision cap.
// Inspect actual outcomes independently of the policy's own retry memory.
import { decide, type Memory } from '../ai.ts'
import { Match } from '../engine.ts'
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
const stats = { games: 0, decisions: 0, longest: 0, successes: 0, stops: 0, flagged: 0 }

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
  let decisions = 0, at = 0
  while (!g.winner) {
    if (++decisions > 4000) throw Error('Possible stall at ' + seed)
    const side = g.actingSeat, v = g.project(side)
    const list = tiers[side] === 2 ? decks[side === 'corp' ? runner : corp].cards : undefined
    const pick = decide(v, tiers[side], memory[side], list, true, policyRoll(seed, v))
    if (trace !== undefined) console.log(v.turn, side, v.phase, v[side].credits, pick.action.label, pick.reason)
    g.apply(side, pick.action.key)
    const transcript = g.transcript.project('runner')
    for (const e of transcript.events ?? []) {
      if (e.at <= at || (e.kind !== 'run' && e.kind !== 'successfulRun') || !e.outcome) continue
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
    at = transcript.logCount
  }
  stats.games++
  stats.decisions += decisions
  stats.longest = Math.max(stats.longest, decisions)
  if (repeated.size) {
    stats.flagged++
    console.log(JSON.stringify({ seed, corp, runner, tiers, repeated: [...repeated] }))
  }
}
console.log(JSON.stringify(stats))
