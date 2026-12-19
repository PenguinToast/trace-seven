/** Offline match pilot. Each seat owns one controller for one game. */
import { remote } from '../shared.ts'
import type { Action, Side, View } from '../../types.ts'
import { choose } from '../../ai.ts'
import type { Context } from '../context.ts'
import { observeDecision, rememberAction, type Memory } from '../memory.ts'
import { rank } from '../policy.ts'
import type { Heist } from '../../heist/model.ts'
import { snapshot, type History } from './features.ts'
import { winProbability, hqProbability, remoteProbability } from './models.ts'
import { information, sample, branch, type Evidence } from './position.ts'
import { visibleGear } from './priors.ts'
import { candidates } from './candidates.ts'

export type Config = {
  worlds: number; width: number; margin: number; support: number
  explain?: boolean
}
export const standard: Config = {
  worlds: 6, width: 5, margin: .045, support: .6,
}
type Explanation = {
  turn: number; valid: number; selected: number
  choices: { action: string; estimate: number; better: number }[]
}
export function counters() {
  return { windows: 0, skipped: 0, searched: 0, changed: 0, branches: 0,
    incomplete: 0, delays: [] as number[], decisions: undefined as Explanation[] | undefined }
}
export type Counts = ReturnType<typeof counters>
type Briefing = Partial<Pick<Heist, 'dossier' | 'scouts' | 'security'>>
type World = NonNullable<ReturnType<typeof sample>>

function trial(x: Context, world: World, choice: Action) {
  const start = branch(x, world)
  if (!start) return
  const { g, synthetic, mem } = start
  const me = x.v.side, a = start.resolve(choice)
  if (!a || synthetic.phase !== 'action' || synthetic.decision !== me) return
  const root = observeDecision(synthetic, 2, mem)
  rememberAction(root, a, mem)
  g.apply(me, a.key)
  const other: Memory = {}
  for (let i = 0; i < 270; i++) {
    if (g.winner) return g.winner === 'draw' ? 0.5 : Number(g.winner === me)
    const side = g.actingSeat, v = g.project(side)
    if (g.turn > x.v.turn && g.active === me && side === me && v.phase === 'action') {
      return winProbability(v)
    }
    g.apply(side, choose(v, 2, side === me ? mem : other))
  }
}

function select(x: Context, opts: Action[], evidence: Evidence, config: Config, stats: Counts) {
  const info = information(x, evidence)
  if (!info || opts.length < 2) { stats.skipped++; return opts[0] }
  const totals = opts.map(() => 0), wins = opts.map(() => 0)
  let valid = 0
  for (let i = 0; i < config.worlds; i++) {
    const w = sample(x, info, i)
    if (!w) { stats.incomplete++; continue }
    const vals = opts.map(choice => trial(x, w, choice))
    stats.branches += opts.length
    if (vals.some(y => y === undefined)) { stats.incomplete++; continue }
    valid++
    vals.forEach((y, j) => {
      totals[j] += y!
      if (y! > vals[0]! + .002) wins[j]++
    })
    // Even if every remaining world favored one challenger, it must still
    // reach the support threshold. Invalid worlds can only lower that bound.
    // Explanations always report the full sample, including its mean values.
    const left = config.worlds - i - 1
    if (!config.explain && left && wins.every(n => n + left < config.support * (valid + left))) {
      stats.searched++
      return opts[0]
    }
  }
  if (valid < Math.ceil(config.worlds * .75)) { stats.skipped++; return opts[0] }
  stats.searched++
  let top = 0
  for (let j = 1; j < opts.length; j++) {
    if (wins[j] >= config.support * valid && totals[j] > totals[top] &&
        totals[j] - totals[0] > config.margin * valid) top = j
  }
  if (top) stats.changed++
  if (config.explain) {
    // Only record projected labels, aggregate values and intended moves.
    // A diagnostic must never serialize a sampled hand or live handle.
    ;(stats.decisions ??= []).push({
      turn: x.v.turn, valid, selected: top,
      choices: opts.map((o, j) => ({
        action: o.label, estimate: totals[j] / valid, better: wins[j],
      })),
    })
  }
  return opts[top]
}

export function expert(me: Side, config: Config, stats: Counts, briefing?: Briefing) {
  let turn = -1, history: History | undefined, gear: string[] | undefined, initialized = false
  const knownGuards = new Map<string, string>()
  return (v: View, m: Memory) => {
    if (me !== v.side || v.runner.deckOrder || v.corp.deckOrder) throw Error('Search requires its own seat projection')
    // Capture a starting slot once. If ice is trashed or replaced, the new
    // handle no longer matches the previously scouted guard.
    if (!initialized) {
      initialized = true
      if (me === 'corp') gear = visibleGear(v)
      if (me === 'runner' && v.turn === 0 && briefing?.scouts) {
        for (const lane of ['hq', 'rd'] as const) {
          const id = briefing.scouts[lane], f = v.servers.find(s => s.id === lane)?.ice[0]
          if (id && f && !f.id) knownGuards.set(f.uid, id)
        }
      }
    }
    if (v.phase !== 'action' || v.active !== me || v.turn === turn) return choose(v, 2, m)
    turn = v.turn
    const t = performance.now()
    stats.windows++
    const x = observeDecision(v, 2, m)
    const scores = new Map<string, number>()
    const normal = rank(x, scores)!.action
    const evidence: Evidence = { gear, security: briefing?.security }
    if (me === 'runner') {
      const prev = history
      evidence.remote = estimateRemotes(x, prev)
      evidence.hq = hqProbability(x.v, prev)
      evidence.ice = briefing?.dossier?.ice
      evidence.guards = knownGuards
      history = snapshot(x.v, prev)
    }
    const choices = candidates(x, normal, scores, config.width)
    const n = stats.searched
    const picked = select(x, choices, evidence, config, stats)
    if (stats.searched > n) stats.delays.push(performance.now() - t)
    rememberAction(x, picked, m)
    return picked.key
  }
}

function estimateRemotes(x: Context, prev?: History) {
  const cache = new Map<string, number>()
  const base = x.agendaProbability
  return (s: View['servers'][number]) => {
    if (!remote(s)) return base(s)
    if (!cache.has(s.id)) cache.set(s.id, remoteProbability(x.v, s, prev))
    return cache.get(s.id)!
  }
}
