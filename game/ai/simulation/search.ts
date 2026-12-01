/** Experimental action-window search. Production choose() stays independent of the engine. */
import { choose } from '../../ai.ts'
import { cards } from '../../catalog.ts'
import type { Action, View } from '../../types.ts'
import { observeDecision, rememberAction, type Memory } from '../memory.ts'
import { rank } from '../policy.ts'
import type { Context } from '../context.ts'
import { information, sample, branch } from './position.ts'

export type Options = { worlds: number; width: number; threshold: number; late?: boolean; reply?: boolean; support?: number; finish?: boolean }
export type Stats = { turns: number; searched: number; simulations: number; changed: number; ms: number; delays: number[] }
export function stats(): Stats {
  return { turns: 0, searched: 0, simulations: 0, changed: 0, ms: 0, delays: [] }
}

function priority(v: View, a: Action) {
  const s = v.servers.find(t => t.id === a.server)
  if (!s) return -1
  if (s.root.some(f => f.id && cards[f.id].type === 'agenda')) return 7
  if (s.root.some(f => (f.counters?.advancement ?? 0) > 0 && !f.id)) return 6
  if (s.id === 'rd' || (s.id === 'hq' && v.corp.hand.length)) return 4
  if (s.root.some(f => !f.id)) return 3
  return 0
}

export function candidates(x: Context, first: Action, scores: Map<string, number>, width: number) {
  const score = (a: Action) => scores.get(a.key) ?? -100
  const offered = x.v.actions.filter(a => ['run', 'play', 'credit', 'draw', 'ability', 'remove-tag'].includes(a.kind) &&
    !a.secondary && !a.dynamic && !a.playWarning && score(a) > -50)
  const ranked = [...offered].sort((a, b) => score(b) - score(a))
  const run = offered.filter(a => a.kind === 'run')
    .sort((a, b) => priority(x.v, b) - priority(x.v, a) || score(b) - score(a))
  const result = [first]
  function add(a?: Action) {
    if (!a || result.length >= width || result.some(t => t.kind === a.kind && t.server === a.server && t.id === a.id && t.abilityMode === a.abilityMode)) return
    result.push(a)
  }
  add(run[0])
  add(ranked.find(a => a.kind !== 'run' && a.key !== first.key))
  for (const a of ranked) add(a)
  return result
}

// Terminal wins and flatlines dominate resource estimates. At horizon we
// can see the Runner's position and visible threat, never the Corp's hand.
export function value(v: View) {
  const r = v.runner, c = v.corp
  const danger = Math.max(0, ...v.servers.slice(3).map(s =>
    Math.max(0, ...s.root.map(f => (!f.id || cards[f.id].type === 'agenda') ?
      Math.min(3, f.counters?.advancement ?? 0) : 0))))
  const tools = r.handSize + v.rig.filter(f => f.id && cards[f.id].type === 'program' && cards[f.id].subtypes.includes('icebreaker')).length
  const money = Math.min(7, r.credits) * .34 + Math.min(12, r.credits) * .08
  const tags = (r.tags || 0) && (r.hand.length < 4 && c.credits >= 4) ? 3 : Math.min(1, r.tags || 0)
  return 4 * r.points - 3 * c.points + money + Math.min(r.hand.length, 5) * .32 +
    .45 * tools - .08 * Math.min(c.credits, 10) - danger * (c.points >= c.goal - 3 ? 1.5 : .7) - tags
}

function rollout(x: Context, world: NonNullable<ReturnType<typeof sample>>, candidate: Action, opts: Options) {
  const start = branch(x, world)
  if (!start) return
  const { g, mem, resolve, synthetic } = start
  const a = resolve(candidate)
  if (!a) return
  const cap = opts.finish ? 2200 : 220
  const cm: Memory = {}
  // Simulated seats see ordinary engine projections. A policy that plays
  // the rest of this turn may adapt to actual reveals in its own branch.
  const root = observeDecision(synthetic, 2, mem)
  rememberAction(root, a, mem)
  g.apply('runner', a.key)
  for (let step = 1; step < cap; step++) {
    if (g.winner) return g.winner === 'runner' ? 36 : -36
    // Stop at the first decision on the boundary turn. This includes any
    // mandatory start-of-turn effects that precede the first decision.
    if (!opts.finish && g.turn > x.v.turn && g.active === (opts.reply ? 'runner' : 'corp')) return value(g.project('runner'))
    const side = g.actingSeat, v = g.project(side)
    g.apply(side, choose(v, 2, side === 'runner' ? mem : cm))
  }
  // An unresolved branch supplies no score. Do not reward a truncated line.
}

export function select(x: Context, best: Action, scores: Map<string, number>, opts: Options, counts: Stats) {
  if (opts.late && x.v.runner.points < 4 && x.v.corp.points < 4 &&
      !x.v.servers.some(s => s.root.some(f => !f.id && (f.counters?.advancement ?? 0) >= 2))) return best
  const info = information(x)
  if (!info) return best
  const actions = candidates(x, best, scores, opts.width)
  if (actions.length < 2) return best
  const totals = actions.map(() => 0)
  const support = actions.map(() => 0)
  let valid = 0
  for (let i = 0; i < opts.worlds; i++) {
    const w = sample(x, info, i)
    if (!w) continue
    const results = actions.map(a => rollout(x, w, a, opts))
    counts.simulations += actions.length
    if (results.some(n => n === undefined)) continue
    results.forEach((n, k) => {
      totals[k] += n!
      if (n! > results[0]! + .1) support[k]++
    })
    valid++
  }
  if (valid < Math.ceil(opts.worlds * .75)) return best
  counts.searched++
  let k = 0
  for (let j = 1; j < actions.length; j++) if (totals[j] > totals[k] && support[j] >= valid * (opts.support ?? 0)) k = j
  if (totals[k] - totals[0] <= opts.threshold * valid) return best
  counts.changed++
  return actions[k]
}

export function pilot(opts: Options, counts: Stats) {
  // Search once when the first action menu of a turn opens. Subsequent
  // clicks, paid abilities and optional prompts keep the standard policy.
  let turn = -1
  return (v: View, memory: Memory) => {
    if (v.side !== 'runner' || v.phase !== 'action' || v.active !== 'runner' || turn === v.turn)
      return choose(v, 2, memory)
    turn = v.turn
    counts.turns++
    const t = performance.now()
    const x = observeDecision(v, 2, memory)
    const scores = new Map<string, number>()
    const best = rank(x, scores)
    if (!best) throw Error('Missing baseline action')
    const previous = counts.searched
    const pick = select(x, best.action, scores, opts, counts)
    rememberAction(x, pick, memory)
    const ms = performance.now() - t
    counts.ms += ms
    if (counts.searched !== previous) counts.delays.push(ms)
    return pick.key
  }
}
