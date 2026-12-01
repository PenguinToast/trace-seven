/** Collect counterfactual outcomes from the same real prefix. Only the
 * terminal label comes from unprojected state. No seed or key enters x. */
import { readFileSync } from 'node:fs'
import { choose, type Memory } from '../ai.ts'
import { observeDecision, rememberAction } from '../ai/memory.ts'
import { rank } from '../ai/policy.ts'
import { counters, decide, expert, standard } from '../ai/simulation/expert.ts'
import { snapshot, type History } from '../ai/simulation/features.ts'
import { remoteProbability } from '../ai/simulation/models.ts'
import { track, record, type Option } from '../ai/simulation/plans.ts'
import { pool, vector, shortlist, type Ranker } from '../ai/simulation/proposals.ts'
import { finale, prepared, spar } from './expertData.ts'
import { plan } from './raidBench.ts'
import type { Heist } from './model.ts'
import type { Match } from '../engine.ts'
import type { Side } from '../types.ts'

type Memories = Record<Side, Memory>
type Choice = [Side, string]

function finish(create: () => Match, prefix: Choice[], m: Memories, option: Option) {
  const g = create()
  for (const [s, k] of prefix) g.apply(s, k)
  const seats = structuredClone(m), v = g.project('runner')
  if (g.actingSeat !== 'runner' || v.phase !== 'action') throw Error('Bad replay boundary')
  const a = v.actions.find(a => a.key === option.first.key)
  if (!a || a.label !== option.first.label) throw Error('Plan replay diverged')
  const x = observeDecision(v, 2, seats.runner)
  const tr = option.intent && track(x.v, option.intent), state = { pending: tr }
  if (tr) record(tr, x, a)
  rememberAction(x, a, seats.runner)
  g.apply('runner', a.key)
  for (let n = 0; !g.winner; n++) {
    if (n >= 4000) throw Error('Training game stalled')
    const side = g.actingSeat, view = g.project(side)
    const key = side === 'runner' ? decide(view, seats.runner, state) : choose(view, 2, seats.corp)
    g.apply(side, key)
  }
  return Number(g.winner === 'runner')
}

// Run a policy through the real opening so it observes the same starting
// guards and mulligan as at evaluation time. Only projected prompts go in.
function openingPick(create: () => Match, prefix: Choice[], menu: Option[], ready?: Heist, model?: Ranker) {
  const stats = counters(), m: Memory = {}, g = create()
  const briefing = ready && { scouts: ready.scouts, dossier: ready.dossier, security: ready.security }
  const play = expert('runner', { ...standard, explain: true, proposal: model && { mode: 'ranked', model } }, stats, briefing)
  for (const [side, key] of prefix) {
    if (side === 'runner' && play(g.project(side), m) !== key) throw Error('Opening prefix differs')
    g.apply(side, key)
  }
  play(g.project('runner'), m)
  const decision = stats.decisions?.[0]
  if (!decision) return menu[0]
  const selected = menu[decision.selected], actual = decision.choices[decision.selected]
  if (actual.action !== selected.first.label || JSON.stringify(actual.intent) !== JSON.stringify(selected.intent))
    throw Error('Opening menu differs')
  return selected
}

function collect(create: () => Match, group: string, mode: string, target: number, audit?: Ranker, ready?: Heist) {
  const g = create(), prefix: Choice[] = [], seats: Memories = { runner: {}, corp: {} }
  let prev: History | undefined, last = -1
  while (!g.winner) {
    if (prefix.length >= 4000) throw Error('Collection stalled')
    const side = g.actingSeat, v = g.project(side)
    if (side === 'runner' && v.active === side && v.phase === 'action' && v.turn !== last) {
      last = v.turn
      const x = observeDecision(v, 2, structuredClone(seats.runner))
      const scores = new Map<string, number>(), best = rank(x, scores)!.action
      const base = x.agendaProbability, history = prev
      x.agendaProbability = s => s.id.startsWith('remote') ? remoteProbability(x.v, s, history) : base(s)
      prev = snapshot(x.v, history)
      if (v.turn === 1 || v.turn === target) {
        if (audit) {
          // Enumerate even the candidates that would never reach the simulator.
          // The resulting maximum is a hindsight bound on this prefix only.
          const { original, all, selected } = shortlist(x, best, scores, 5, { mode: 'ranked', model: audit })
          const outcomes = new Map(all.map(o => [o, finish(create, prefix, seats, o)]))
          const any = (menu: Option[]) => Math.max(...menu.map(o => outcomes.get(o)!))
          console.log(JSON.stringify({ group, mode, turn: v.turn, runner: v.runner.identity.id, size: all.length,
            stock: outcomes.get(original[0]), prior: any(original), ranked: any(selected), pool: any(all),
            priorPick: outcomes.get(openingPick(create, prefix, original, ready)),
            rankedPick: outcomes.get(openingPick(create, prefix, selected, ready, audit)) }))
          return
        }
        const { original, all } = pool(x, best, scores, 5)
        // Always include the original menu. Rotate the extra offers so
        // uncommon actions and all lanes can earn labels under the cap.
        const extras = all.slice(original.length), skip = extras.length ? (prefix.length + target) % extras.length : 0
        const list = [...original, ...extras.slice(skip), ...extras.slice(0, skip)].slice(0, 12)
        const rows = list.map(o => ({
          x: vector(x, o, scores), y: finish(create, prefix, seats, o),
          family: o.intent?.kind ?? o.first.kind,
        }))
        console.log(JSON.stringify({ group, mode, turn: v.turn, runner: v.runner.identity.id, old: original.length, rows }))
      }
      if (v.turn >= target) break
    }
    const key = choose(v, 2, seats[side])
    prefix.push([side, key])
    g.apply(side, key)
  }
}

if (process.argv[1]?.endsWith('/proposalData.ts')) {
  const [prefix, count, offset = '0', path] = process.argv.slice(2)
  const audit: Ranker | undefined = path ? JSON.parse(readFileSync(path, 'utf8')) : undefined
  if (!prefix || !Number.isSafeInteger(+count) || +count < 1 || !Number.isSafeInteger(+offset) || +offset < 0)
    throw Error('Usage: proposalData.ts prefix count [offset [audit-weights.json]]')
  for (let i = +offset; i < +offset + +count; i++) {
    const level = Math.floor(i / 12) % 2 ? 4 : 1
    const { h, seed } = plan(prefix, i, level)
    const ready = prepared(h, seed)
    const turn = 2 + (Math.floor(i / 24) + i) % 6
    if (ready) collect(() => finale(ready, seed), seed, 'heist' + level, turn, audit, ready)
    if (i % 4 === 0) {
      const family = Math.floor(i / 4) % 2 ? 'advanced' : 'faction'
      collect(() => spar(prefix, Math.floor(i / 8), family), seed, family, turn, audit)
    }
  }
}
