/** Hindsight-only action probes. Use expertBench.ts for actual search comparisons. */
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { choose, type Memory } from '../ai.ts'
import { candidates } from '../ai/simulation/candidates.ts'
import { observeDecision, rememberAction } from '../ai/memory.ts'
import { rank } from '../ai/policy.ts'
import { information } from '../ai/simulation/position.ts'
import type { View } from '../types.ts'
import { prepared, finale as match } from './expertData.ts'
import { heistLevel, type Heist } from './model.ts'
import { plan } from './raidBench.ts'

type Deal = { seed: string; h: Heist }

type Decide = (v: View, m: Memory) => string

type Future = { turn: number; index: number }
function finale({ h, seed }: Deal, decide?: Decide, future?: Future) {
  if (h.job !== 'hq') return { win: false, reason: 'prep' }
  const g = match(h, seed)
  const memories: Record<'corp' | 'runner', Memory> = { corp: {}, runner: {} }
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
  return { win: g.winner === 'runner', reason: g.reason }
}

// Hindsight diagnostic only. Replay a baseline loss with one different
// opening action on one turn. Keep the original seats for every later
// choice. The final results are NEVER available to the search policy.
function probe(d: Deal, width: number, futures: number) {
  const forks: { turn: number; key: string; action: string }[] = []
  let seen = -1
  const base = finale(d, (v, m) => {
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
      const end = finale(d, (v, m) => {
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
      const normal = finale(d, undefined, future).win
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

if (process.argv[1]?.endsWith('/searchBench.ts')) {
  const { values: v } = parseArgs({ options: {
    prefix: { type: 'string' }, count: { type: 'string', default: '12' }, start: { type: 'string', default: '0' },
    cases: { type: 'boolean' }, probe: { type: 'boolean' },
    futures: { type: 'string', default: '0' }, width: { type: 'string', default: '4' },
  } })
  const start = Number(v.start), count = Number(v.count), futures = Number(v.futures), width = Number(v.width)
  const integer = (n: number, min: number) => Number.isSafeInteger(n) && n >= min
  if (!v.probe || !integer(start, 0) || !integer(count, 1) || !integer(futures, 0) || !integer(width, 2) ||
      !!v.prefix === !!v.cases)
    throw Error('Use --probe --prefix NAME [--count N --start OFFSET --futures N] or --probe --cases < deals.jsonl')
  const emit = (d: Deal) => console.log(JSON.stringify(probe(d, width, futures)))
  if (v.cases) {
    for (const line of readFileSync(0, 'utf8').split('\n').filter(Boolean)) {
      const d = JSON.parse(line) as Deal
      if (typeof d.seed !== 'string' || d.h?.job !== 'hq') throw Error('Expected a frozen finale')
      emit(d)
    }
  } else {
    for (let i = start; i < start + count; i++) for (const tier of [1, 4] as const) {
      const { h, seed } = plan(v.prefix!, i, tier)
      emit({ seed, h: prepared(h, seed) ?? h })
    }
  }
}
