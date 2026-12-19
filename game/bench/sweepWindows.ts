// Pipe RUNNER_REVIEW=1 league evaluation rows here. Only the offline
// evaluator replays alternative futures. No results go back to either bot.
import { dirname, resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { choose, type Memory } from '../ai.ts'
import { observeDecision, rememberAction } from '../ai/memory.ts'
import { cards } from '../catalog.ts'
import { Match } from '../engine.ts'
import { policyRoll } from '../policyRoll.ts'
import { library } from '../lists.ts'
import type { Side, View } from '../types.ts'
import { sweepCard, sweepClicks, sweepInGrip, sweepPlay } from './runnerReview.ts'
import { worlds2026 } from './worlds2026.ts'

const decks = { ...library, ...worlds2026().decks }
const current = { choose, observeDecision, rememberAction }
const path = process.env.BASELINE
const baseline: typeof current | undefined = path ? {
  choose: (await import(resolve(path))).choose,
  ...await import(resolve(dirname(path), 'ai/memory.ts')),
} : undefined
function pilot(name: string) {
  if (name === 'new') return current
  if (name === 'baseline' && baseline) return baseline
  throw Error('Expected Hard new or baseline with BASELINE set to its ai.ts')
}
function* orders(remaining: string[]): Generator<string[]> {
  if (!remaining.length) yield []
  for (const id of remaining)
    for (const tail of orders(remaining.filter(s => s !== id))) yield [id, ...tail]
}
function decision(g: Match) {
  const v = g.project(g.active)
  return v.side === v.decision ? v : g.project(v.decision)
}
type Row = {
  seed: string; aiSalt?: string; c: string; r: string; variant: string; winner: Side
  steps: number; swaps?: unknown[]; runnerReview?: { sweeps: number }
}
function review({ seed, aiSalt, c, r, variant, winner, steps }: Row) {
  const [left, right] = variant.split(',').map(pilot)
  const bots = { corp: left, runner: right }
  const memory: Record<Side, Memory> = { corp: {}, runner: {} }
  const history: [Side, string][] = []
  const start = () => new Match(seed, decks[c], decks[r])
  const normal = (g: Match, v: View, m: typeof memory) =>
    bots[v.side].choose(v, 'hard', m[v.side], decks[v.side === 'corp' ? r : c].cards, true, policyRoll(seed, v, g.decisionNumber, aiSalt))
  const stops: Record<string, number> = {}
  function stop(reason: string) {
    stops[reason] = (stops[reason] ?? 0) + 1
  }

  // Restore both the engine (including pending effects and RNG) and
  // the pilots' memories from before the real choice. Only force basic
  // runs and the payoff. Let the pilots handle all intervening prompts.
  function attempt(origin: View, order: string[], finish: boolean) {
    const g = start(), m = structuredClone(memory)
    for (const [side, key] of history) g.apply(side, key)
    let next = 0, before: number | undefined, decisions = 0, clicksAtPlay = 0
    while (!g.winner && g.turn === origin.turn && g.active === 'runner') {
      if (++decisions > 4000) throw Error('Stalled fork ' + seed)
      const v = decision(g)
      if (v.side !== 'runner' || v.phase !== 'action' || v.run) {
        g.apply(v.side, normal(g, v, m))
        continue
      }
      if (before !== undefined) break
      if (next && !v.centralRuns?.includes(order[next - 1])) return stop('failed-' + order[next - 1])
      const a = next === order.length ? v.actions.find(sweepPlay)
        : v.actions.find(t => t.kind === 'run' && t.server === order[next])
      if (!a) {
        const events = v.runner.hand.filter(f => sweepCard(f.id))
        if (!events.length) return stop('lostEvent')
        if (!v.runner.clicks) return stop('clicks')
        if (next === order.length && events.every(f => v.runner.credits < (cards[f.id!].cost ?? 0)))
          return stop('credits')
        return stop('unavailable')
      }
      if (next === order.length) {
        before = v.runner.points
        clicksAtPlay = v.runner.clicks
      } else next++
      const x = right.observeDecision(v, 'hard', m.runner, decks[c].cards)
      right.rememberAction(x, a, m.runner)
      g.apply(v.side, a.key)
    }
    if (before === undefined) return stop(g.winner ? g.winner + 'Win' : 'turnEnded')
    const gain = g.project('runner').runner.points - before, won = g.winner === 'runner'
    // Follow the first window all the way through. Choosing the one
    // that later wins would also select for favorable future draws.
    while (finish && !g.winner) {
      if (++decisions > 4000) throw Error('Stalled continuation ' + seed)
      const v = decision(g)
      g.apply(v.side, normal(g, v, m))
    }
    return {
      step: history.length + 1, turn: origin.turn, order, clicksAtPlay,
      setupGain: before - origin.runner.points, gain, won, winner: finish ? g.winner : undefined,
    }
  }

  const g = start(), windows = []
  let candidates = 0, saw = false
  while (!g.winner) {
    if (history.length >= steps) throw Error('Replay exceeded recorded length ' + seed)
    const v = decision(g)
    if (sweepInGrip(v)) {
      saw = true
      if (sweepClicks(v)) {
        candidates++
        const todo = ['rd', 'hq', 'archives'].filter(id => !v.centralRuns?.includes(id))
        for (const order of orders(todo)) {
          const play = attempt(v, order, !windows.length)
          if (play) {
            windows.push(play)
            break // First playable order at this decision, never the best result.
          }
        }
      }
    }
    const key = normal(g, v, memory)
    if (v.side === 'runner' && sweepPlay(v.actions.find(a => a.key === key)!))
      throw Error('Replay unexpectedly used the event ' + seed)
    history.push([v.side, key])
    g.apply(v.side, key)
  }
  if (history.length !== steps || g.winner !== winner) throw Error('Replay diverged ' + seed)
  // A final draw can resolve after the Runner's last choice. Keep that
  // distinct from having the event at a decision, even with no clicks.
  const inGripAtEnd = g.runner.hand.some(f => sweepCard(f.id))
  const leftInStack = g.runner.deck.filter(f => sweepCard(f.id)).length
  return { seed, aiSalt, variant, saw, inGripAtEnd, leftInStack, candidates, stops, windows }
}

for await (const line of createInterface({ input: process.stdin })) {
  if (!line.trim()) continue
  const row: Row = JSON.parse(line)
  if (!row.runnerReview) throw Error('Evaluate with RUNNER_REVIEW=1')
  if (row.swaps?.length || !decks[row.c] || !decks[row.r]) throw Error('Use unmodified preset or Worlds decks')
  if (row.winner === 'corp' && !row.runnerReview.sweeps && Object.keys(decks[row.r].cards).some(sweepCard))
    console.log(JSON.stringify(review(row)))
}
