/** Offline match pilot. Each seat owns one controller for one game. */
import type { Side, View } from '../../types.ts'
import { choose } from '../../ai.ts'
import type { Context } from '../context.ts'
import { observeDecision, rememberAction, type Memory } from '../memory.ts'
import { rank } from '../policy.ts'
import type { Heist } from '../../heist/model.ts'
import { snapshot, type History } from './features.ts'
import { winProbability, hqProbability, remoteProbability } from './models.ts'
import { information, sample, branch, type Evidence } from './position.ts'
import { visibleGear } from './priors.ts'
import { follow, options, record, track, type Track, type Option } from './plans.ts'
import { value } from './search.ts'

export type Config = {
  worlds: number; width: number; margin: number; support: number
  plans: boolean; beliefs: boolean; learned: boolean
  explain?: boolean
}
export const standard: Config = {
  worlds: 6, width: 5, margin: .045, support: .6, plans: true, beliefs: true, learned: true,
}
type Explanation = {
  turn: number; valid: number; selected: number
  choices: { action: string; intent?: Option['intent']; estimate: number; better: number }[]
}
export function counters() {
  return { windows: 0, skipped: 0, searched: 0, changed: 0, continued: 0, interrupted: 0, branches: 0,
    incomplete: 0, delays: [] as number[], selected: {} as Record<string, number>, decisions: undefined as Explanation[] | undefined }
}
export type Counts = ReturnType<typeof counters>
type Briefing = Partial<Pick<Heist, 'dossier' | 'scouts' | 'security'>>
type World = NonNullable<ReturnType<typeof sample>>

function decide(v: View, mem: Memory, state: { pending?: Track }, stats?: Counts) {
  if (!state.pending) return choose(v, 2, mem)
  if (state.pending.turn !== v.turn || v.active !== v.side) {
    state.pending = undefined
    return choose(v, 2, mem)
  }
  const x = observeDecision(v, 2, mem)
  const normal = rank(x)!.action
  const next = follow(x, state.pending, normal)
  if (next) {
    if (stats && v.phase === 'action') stats.continued++
    record(state.pending, x, next)
  } else if (v.phase === 'action' && !v.run) {
    if (stats && !state.pending.started) stats.interrupted++
    state.pending = undefined
  }
  const a = next ?? normal
  rememberAction(x, a, mem)
  return a.key
}

function trial(x: Context, world: World, choice: Option, config: Config) {
  const start = branch(x, world)
  if (!start) return
  const { g, synthetic, mem } = start
  const me = x.v.side, a = start.resolve(choice.first)
  if (!a || synthetic.phase !== 'action' || synthetic.decision !== me) return
  const t = choice.intent && track(synthetic, choice.intent)
  const state = { pending: t }
  const root = observeDecision(synthetic, 2, mem)
  if (t) record(t, root, a)
  rememberAction(root, a, mem)
  g.apply(me, a.key)
  const other: Memory = {}
  for (let i = 0; i < 270; i++) {
    if (g.winner) return Number(g.winner === me)
    const side = g.actingSeat, v = g.project(side)
    if (g.turn > x.v.turn && g.active === me && side === me && v.phase === 'action') {
      if (config.learned) return winProbability(v)
      const scalar = value(v) * (me === 'runner' ? 1 : -1)
      return 1 / (1 + Math.exp(-scalar / 9))
    }
    g.apply(side, side === me ? decide(v, mem, state) : choose(v, 2, other))
  }
}

function select(x: Context, opts: Option[], evidence: Evidence, config: Config, stats: Counts) {
  const info = information(x, evidence)
  if (!info || opts.length < 2) { stats.skipped++; return opts[0] }
  const totals = opts.map(() => 0), wins = opts.map(() => 0)
  let valid = 0
  for (let i = 0; i < config.worlds; i++) {
    const w = sample(x, info, i)
    if (!w) { stats.incomplete++; continue }
    const vals = opts.map(choice => trial(x, w, choice, config))
    stats.branches += opts.length
    if (vals.some(y => y === undefined)) { stats.incomplete++; continue }
    valid++
    vals.forEach((y, j) => {
      totals[j] += y!
      if (y! > vals[0]! + .002) wins[j]++
    })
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
        action: o.first.label, intent: o.intent, estimate: totals[j] / valid, better: wins[j],
      })),
    })
  }
  const selection = top === 0 ? 'stock' : opts[top].intent?.kind ?? 'action'
  stats.selected[selection] = (stats.selected[selection] ?? 0) + 1
  return opts[top]
}

export function expert(me: Side, config: Config, stats: Counts, briefing?: Briefing) {
  const state: { pending?: Track } = {}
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
    if (v.phase !== 'action' || v.active !== me || v.turn === turn) return decide(v, m, state, stats)
    turn = v.turn
    state.pending = undefined
    const t = performance.now()
    stats.windows++
    const x = observeDecision(v, 2, m)
    const scores = new Map<string, number>()
    const normal = rank(x, scores)!.action
    const evidence: Evidence = { gear, security: briefing?.security }
    if (config.beliefs && me === 'runner') {
      const prev = history
      // The same beliefs inform the real plan shortlist and the sampled
      // worlds. The two simulated policies never receive the hidden draws.
      evidence.remote = estimateRemotes(x, prev)
      evidence.hq = hqProbability(x.v, prev)
      evidence.ice = briefing?.dossier?.ice
      evidence.guards = knownGuards
      history = snapshot(x.v, prev)
      x.agendaProbability = evidence.remote
    }
    const choices = options(x, normal, scores, config.width, config.plans)
    const n = stats.searched
    const picked = select(x, choices, evidence, config, stats)
    if (stats.searched > n) stats.delays.push(performance.now() - t)
    if (picked.intent) {
      state.pending = track(x.v, picked.intent)
      record(state.pending, x, picked.first)
    }
    rememberAction(x, picked.first, m)
    return picked.first.key
  }
}

function estimateRemotes(x: Context, prev?: History) {
  const cache = new Map<string, number>()
  const base = x.agendaProbability
  return (s: View['servers'][number]) => {
    if (!s.id.startsWith('remote')) return base(s)
    if (!cache.has(s.id)) cache.set(s.id, remoteProbability(x.v, s, prev))
    return cache.get(s.id)!
  }
}

// Isolate the inexpensive remote prediction from world sampling. The regular
// pilot keeps its own priorities, credit estimates and safety thresholds.
export function remotePilot() {
  let last: History | undefined, prev: History | undefined
  return (v: View, mem: Memory) => {
    if (v.side !== 'runner' || v.corp.deckOrder || v.runner.deckOrder) throw Error('Expected Runner view')
    if (v.phase !== 'action' || v.active !== 'runner') return choose(v, 2, mem)
    const x = observeDecision(v, 2, mem)
    if (last?.turn !== v.turn) {
      prev = last
      last = snapshot(x.v, prev)
    }
    x.agendaProbability = estimateRemotes(x, prev)
    const a = rank(x)!.action
    rememberAction(x, a, mem)
    return a.key
  }
}
