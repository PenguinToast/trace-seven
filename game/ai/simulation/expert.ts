/** Offline match pilot. Each seat owns one controller for one game. */
import type { Side, View } from '../../types.ts'
import { choose } from '../../ai.ts'
import type { Context } from '../context.ts'
import { observeDecision, rememberAction, type Memory } from '../memory.ts'
import { rank } from '../policy.ts'
import type { Heist } from '../../heist/model.ts'
import { snapshot, type History } from './features.ts'
import { winProbability, hqProbability, remoteProbability, type Net } from './models.ts'
import { information, sample, branch, type Evidence } from './position.ts'
import { openingSlots, visibleGear } from './priors.ts'
import { follow, options, record, track, type Track, type Option } from './plans.ts'
import { value } from './search.ts'
import { shortlist, type Proposal } from './proposals.ts'

export type Config = {
  worlds: number; width: number; margin: number; support: number
  plans: boolean; beliefs: boolean; learned: boolean
  explain?: boolean
  proposal?: Proposal
  deepOpening?: boolean
  confirm?: boolean
  inferOpening?: boolean
  runnerModel?: Net
}
export const standard: Config = {
  worlds: 6, width: 5, margin: .045, support: .6, plans: true, beliefs: true, learned: true,
}
type Explanation = {
  turn: number; valid: number; selected: number
  check?: { challenger: number; valid: number; gained: number; lost: number }
  choices: { action: string; intent?: Option['intent']; estimate: number; better: number; proposal?: number }[]
}
export function counters() {
  return { windows: 0, skipped: 0, searched: 0, changed: 0, continued: 0, interrupted: 0, branches: 0,
    incomplete: 0, checked: 0, vetoed: 0, extraOffered: 0, extraPlayed: 0, delays: [] as number[], selected: {} as Record<string, number>, decisions: undefined as Explanation[] | undefined }
}
export type Counts = ReturnType<typeof counters>
type Briefing = Partial<Pick<Heist, 'dossier' | 'scouts' | 'security'>> & { responseTarget?: 'hq' | 'rd' }
type World = NonNullable<ReturnType<typeof sample>>

export function decide(v: View, mem: Memory, state: { pending?: Track }, stats?: Counts) {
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

function trial(x: Context, world: World, choice: Option, config: Config, finish = false) {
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
  // On opening turns the price of this run can determine whether an
  // extra-click engine comes online next turn. Allow that turn to resolve.
  const horizon = config.deepOpening && me === 'runner' && x.v.turn <= 2 ? 2 : 1
  const limit = finish ? 4000 : 270 * horizon
  for (let i = 0; i < limit; i++) {
    if (g.winner) return Number(g.winner === me)
    const side = g.actingSeat, v = g.project(side)
    if (!finish && g.turn >= x.v.turn + horizon && g.active === me && side === me && v.phase === 'action') {
      if (config.learned) return winProbability(v, config.runnerModel)
      const scalar = value(v) * (me === 'runner' ? 1 : -1)
      return 1 / (1 + Math.exp(-scalar / 9))
    }
    g.apply(side, side === me ? decide(v, mem, state) : choose(v, 2, other))
  }
}

function select(x: Context, opts: Option[], evidence: Evidence, config: Config, stats: Counts, ratings?: number[]) {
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
  // A bounded preference breaks close disagreements. A real majority of
  // simulated positions must still favor the challenger over the baseline.
  const adjusted = totals.map((n, j) => n + (ratings && config.proposal?.mode === 'hybrid'
    ? valid * .07 * Math.tanh(ratings[j] - ratings[0]) : 0))
  for (let j = 1; j < opts.length; j++) {
    if (wins[j] >= config.support * valid && adjusted[j] > adjusted[top] &&
        adjusted[j] - adjusted[0] > config.margin * valid) top = j
  }
  let check: Explanation['check']
  if (top && config.confirm) {
    // The original six worlds selected the challenger. Finish both lines
    // in disjoint worlds to check whether its apparent edge survives.
    check = { challenger: top, valid: 0, gained: 0, lost: 0 }
    stats.checked++
    for (let i = 0; i < config.worlds; i++) {
      const w = sample(x, info, config.worlds + i)
      if (!w) { stats.incomplete++; continue }
      const base = trial(x, w, opts[0], config, true)
      const alt = trial(x, w, opts[top], config, true)
      stats.branches += 2
      if (base === undefined || alt === undefined) { stats.incomplete++; continue }
      check.valid++
      if (alt > base) check.gained++
      if (alt < base) check.lost++
    }
    if (check.valid < Math.ceil(config.worlds * .75) || check.lost > check.gained) {
      stats.vetoed++
      top = 0
    }
  }
  if (top) stats.changed++
  if (config.explain) {
    // Only record projected labels, aggregate values and intended moves.
    // A diagnostic must never serialize a sampled hand or live handle.
    ;(stats.decisions ??= []).push({
      turn: x.v.turn, valid, selected: top, check,
      choices: opts.map((o, j) => ({
        action: o.first.label, intent: o.intent, estimate: totals[j] / valid, better: wins[j], proposal: ratings?.[j],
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
      if (me === 'runner' && config.inferOpening) {
        const known = openingSlots(v, briefing?.dossier, briefing?.responseTarget)
        if (known.root) (m.knownRoots ??= {})[known.root.uid] = known.root.id
        if (known.guard) knownGuards.set(known.guard.uid, known.guard.id)
      }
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
    const menu = config.proposal && me === 'runner' ? shortlist(x, normal, scores, config.width, config.proposal) : undefined
    const choices = menu?.selected ?? options(x, normal, scores, config.width, config.plans)
    stats.extraOffered += menu?.extras.length ?? 0
    const n = stats.searched
    const picked = select(x, choices, evidence, config, stats, menu?.ratings)
    if (menu?.extras.includes(picked)) stats.extraPlayed++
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
