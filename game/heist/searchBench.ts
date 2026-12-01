/** Offline, paired heists. No saves, match database, or server are used. */
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { choose, type Memory } from '../ai.ts'
import { candidates, pilot, stats, type Options } from '../ai/simulation/search.ts'
import { observeDecision, rememberAction } from '../ai/memory.ts'
import { rank } from '../ai/policy.ts'
import { information } from '../ai/simulation/position.ts'
import type { View } from '../types.ts'
import { Match } from '../engine.ts'
import { equip, prepare, route } from './campaignBench.ts'
import { equipmentFor } from './kits.ts'
import { heistLevel, nextHeist, raid, type Heist, type Security } from './model.ts'
import { plan, play } from './raidBench.ts'
import { heistDeal } from './setup.ts'

type Deal = { seed: string; h: Heist }

// Play both preps once. A death here counts against both arms. The two
// finalists receive identical gear, mulligan, board and initial randomness.
function deal(prefix: string, i: number, security: Security): Deal {
  const { h: map, seed } = plan(prefix, i, 1)
  const [a, b] = route(map, true)
  let h: Heist = { ...map, security, job: a.job, first: a.job }
  while (h.job !== 'hq') {
    const end = play(prepare(h), seed)
    if (end.reason === 'Flatline') return { seed, h }
    h = nextHeist(end.heist, end.winner === 'runner' ? raid(h)!.loot : undefined, undefined, b.job)
  }
  const ready = equip(h, true, false)
  ready.gear = equipmentFor(ready).filter(id => ready.gear!.includes(id))
  return { seed, h: ready }
}

type Decide = (v: View, m: Memory) => string

type Future = { turn: number; index: number }
function finale({ h, seed }: Deal, opts?: Options, diagnostic?: Decide, future?: Future) {
  const counts = stats()
  if (h.job !== 'hq') return { win: false, reason: 'prep', counts }
  const { corp, runner, setup } = heistDeal(h, seed)
  const g = new Match(seed + '/hq', corp, runner, { heist: h, setup })
  const memories: Record<'corp' | 'runner', Memory> = { corp: {}, runner: {} }
  const decide = diagnostic ?? (opts && pilot(opts, counts))
  let shifted = false
  for (let steps = 0; !g.winner; steps++) {
    if (steps >= 4000) throw Error('Match stalled on ' + seed)
    const side = g.actingSeat, view = g.project(side)
    if (future && !shifted && side === 'runner' && view.phase === 'action' && view.turn === future.turn) {
      // Preserve the public decision, deck orders and every random event
      // up to it. Pair subsequent offsets by call index across the arms.
      const random = g.random.bind(g)
      let i = 0
      g.random = n => {
        const offset = createHash('sha256').update([seed, 'probe', future.turn, future.index, i++].join('/')).digest().readUInt32BE()
        return (random(n) + offset % n) % n
      }
      shifted = true
    }
    const key = side === 'runner' && decide
      ? decide(view, memories.runner)
      : choose(view, side === 'runner' ? 2 : heistLevel(h), memories[side])
    g.apply(side, key)
  }
  return { win: g.winner === 'runner', reason: g.reason, counts }
}

// Hindsight diagnostic only. Replay a baseline loss with one different
// opening action on one turn. Keep the original seats for every later
// choice. The final results are NEVER available to the search policy.
function probe(d: Deal, width: number, futures: number) {
  const forks: { turn: number; key: string; action: string }[] = []
  let seen = -1
  const base = finale(d, undefined, (v, m) => {
    if (v.phase !== 'action' || v.active !== 'runner' || seen === v.turn) return choose(v, 2, m)
    seen = v.turn
    const x = observeDecision(v, 2, m), scores = new Map<string, number>()
    const best = rank(x, scores)!.action
    if (information(x)) {
      for (const a of candidates(x, best, scores, width).slice(1))
        forks.push({ turn: v.turn, key: a.key, action: [a.kind, a.id ?? a.server].filter(Boolean).join(' ') })
    }
    rememberAction(x, best, m)
    return best.key
  })
  const row = { seed: d.seed, tier: d.h.security, result: base.reason, base: base.win }
  if (base.win || d.h.job !== 'hq') return { ...row, tried: 0 }
  let tried = 0
  for (const fork of forks) {
    tried++
    function alternate(future?: Future) {
      let forced = false
      const end = finale(d, undefined, (v, m) => {
        if (forced || v.turn !== fork.turn || v.phase !== 'action' || v.active !== 'runner') return choose(v, 2, m)
        const x = observeDecision(v, 2, m), a = v.actions.find(t => t.key === fork.key)
        if (!a) throw Error('Diverged before a forced choice on ' + d.seed)
        forced = true
        rememberAction(x, a, m)
        return a.key
      }, future)
      if (!forced) throw Error('Did not reach the forced decision')
      return end.win
    }
    if (!alternate()) continue
    const rescued = { turn: fork.turn, action: fork.action }
    if (!futures) return { ...row, tried, rescued }
    let before = 0, after = 0, gains = 0, losses = 0
    for (let index = 0; index < futures; index++) {
      const future = { turn: fork.turn, index }
      const normal = finale(d, undefined, undefined, future).win
      const changed = alternate(future)
      before += Number(normal)
      after += Number(changed)
      gains += Number(!normal && changed)
      losses += Number(normal && !changed)
    }
    return { ...row, tried, rescued, futures: { n: futures, before, after, gains, losses } }
  }
  return { ...row, tried }
}

function pair(d: Deal, opts: Options) {
  const base = finale(d), search = finale(d, opts)
  return {
    seed: d.seed, tier: d.h.security, runner: d.h.runner, corp: d.h.corp,
    base: base.win, search: search.win, before: base.reason, after: search.reason,
    ...search.counts,
  }
}
type Pair = ReturnType<typeof pair>

function summary(data: Pair[]) {
  // Treatment and control are correlated. Compute the interval on the
  // within-seed differences. Never treat the sampled worlds as extra games.
  for (const tier of new Set(data.map(row => row.tier))) {
    const rows = data.filter(r => r.tier === tier), n = rows.length
    if (new Set(rows.map(r => r.seed)).size !== n) throw Error('Duplicate deal within tier ' + tier)
    const gains = rows.filter(r => r.search && !r.base).length
    const losses = rows.filter(r => !r.search && r.base).length
    const mean = (gains - losses) / n
    const variance = (gains + losses - n * mean ** 2) / (n - 1)
    const delays = rows.flatMap(r => r.delays).sort((a, b) => a - b)
    const quantile = (p: number) => delays.length ? +(delays[Math.floor(delays.length * p)]).toFixed(2) : null
    const sum = (k: 'turns' | 'searched' | 'changed' | 'simulations') => rows.reduce((s, v) => s + v[k], 0)
    console.log(JSON.stringify({
      tier, attempts: n, prepDeaths: rows.filter(r => r.before === 'prep').length,
      baselineWins: rows.filter(r => r.base).length, searchWins: rows.filter(r => r.search).length, gains, losses,
      deltaPoints: +(mean * 100).toFixed(2),
      paired95HalfWidth: n > 1 ? +(196 * Math.sqrt(variance / n)).toFixed(2) : null,
      turns: sum('turns'), searched: sum('searched'), changed: sum('changed'), simulations: sum('simulations'),
      medianSearchMs: quantile(.5), p95SearchMs: quantile(.95),
    }))
  }
}

function main() {
  const { values: v } = parseArgs({ options: {
    prefix: { type: 'string' }, count: { type: 'string', default: '12' }, start: { type: 'string', default: '0' },
    cases: { type: 'boolean' }, summarize: { type: 'boolean' }, probe: { type: 'boolean' },
    futures: { type: 'string', default: '0' },
    horizon: { type: 'string', default: 'reply' }, late: { type: 'boolean' },
    worlds: { type: 'string', default: '6' }, width: { type: 'string', default: '4' },
    threshold: { type: 'string', default: '1.5' }, support: { type: 'string', default: '.67' },
  } })
  const stdin = () => readFileSync(0, 'utf8').split('\n').filter(l => l.trim()).map(l => JSON.parse(l))
  if (v.summarize) return summary(stdin())
  const start = Number(v.start), count = Number(v.count), futures = Number(v.futures)
  const opts: Options = {
    worlds: Number(v.worlds), width: Number(v.width), threshold: Number(v.threshold), support: Number(v.support),
    late: v.late, reply: v.horizon === 'reply', finish: v.horizon === 'game',
  }
  const integer = (n: number, min: number) => Number.isSafeInteger(n) && n >= min
  if (!integer(start, 0) || !integer(futures, 0) || (futures > 0 && !v.probe) || !integer(count, 1) || !integer(opts.worlds, 1) || !integer(opts.width, 2) ||
      !Number.isFinite(opts.threshold) || opts.threshold < 0 || !(opts.support! >= 0 && opts.support! <= 1) ||
      !['turn', 'reply', 'game'].includes(v.horizon) || !!v.prefix === !!v.cases)
    throw Error('Choose --prefix NAME [--count N --start OFFSET] or --cases < deals.jsonl. ' +
      'Optional: --horizon turn|reply|game --late --worlds N --width N --threshold GAIN --support FRACTION | --probe [--futures N]')
  const emit = (d: Deal) => console.log(JSON.stringify(v.probe ? probe(d, opts.width, futures) : pair(d, opts)))
  if (v.cases) {
    for (const d of stdin() as Deal[]) {
      if (typeof d.seed !== 'string' || d.h.job !== 'hq') throw Error('Expected a frozen finale')
      emit(d)
    }
  } else {
    for (let i = start; i < start + count; i++)
      for (const tier of [1, 4] as const) emit(deal(v.prefix!, i, tier))
  }
}

if (process.argv[1]?.endsWith('/searchBench.ts')) main()
