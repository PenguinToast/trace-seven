/** Matched headless workloads for the TypeScript and Rust engines. */
import { writeFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { Match } from '../../engine.ts'
import { matchups } from '../neural/decks.ts'
import { economy, gatewayPair, randomChoice, runs } from './oracle.ts'

const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }

function run(games: number, seed: string, parallel: number, mode: 'economy' | 'runs' | 'random') {
  const lanes = Array<{ index: number; game: Match; lastAction: number; step: number } | undefined>(Math.min(parallel, games))
  const wins = { corp: 0, runner: 0 }
  let next = 0, finished = 0, steps = 0, decisions = 0, actions = 0
  // FNV-1a over four unsigned integers per prompt, with one multiply per integer.
  let digest = 2166136261
  const mix = (n: number) => { digest = Math.imul(digest ^ n, 16777619) }
  const start = performance.now()
  while (finished < games) {
    // A finished lane is refilled on the following sweep.
    for (let lane = 0; lane < lanes.length; lane++) {
      let current = lanes[lane]
      if (!current) {
        if (next === games) continue
        const index = next++
        const [corp, runner] = pairs[index % pairs.length]
        const game = new Match(seed + '/' + index, corp, runner, undefined, undefined, false,
          corp.format === runner.format ? corp.format : undefined, timing, 'headless')
        current = lanes[lane] = { index, game, lastAction: 0, step: 0 }
      }
      const { game, index } = current
      const side = game.actingSeat, view = game.project(side)
      if (current.step >= 6000) throw Error('Incomplete benchmark game ' + index)
      const choice = mode === 'random' ? randomChoice(seed + '/' + index, current.step, view.actions) :
        mode === 'runs' ? runs(view, index, current.lastAction) : economy(view, index)
      current.step++
      if (side === 'runner' && view.phase === 'action') current.lastAction = view.turn
      mix(index)
      mix(Number(side === 'runner'))
      mix(view.actions.length)
      mix(choice)
      steps++
      decisions += Number(view.actions.length > 1)
      actions += view.actions.length
      game.apply(side, view.actions[choice].key)
      if (game.winner) {
        wins[game.winner]++
        finished++
        lanes[lane] = undefined
      }
    }
  }
  const seconds = (performance.now() - start) / 1000
  return { seconds, games, steps, decisions, actions, wins, digest: digest >>> 0 }
}

const { values } = parseArgs({ options: {
  games: { type: 'string', default: '64' }, warmup: { type: 'string', default: '4' },
  seed: { type: 'string', default: 'speed' }, parallel: { type: 'string', default: '16' },
  output: { type: 'string' },
  pool: { type: 'string', default: 'starter' },
  mode: { type: 'string', default: 'economy' },
} })
const games = Number(values.games), warmup = Number(values.warmup), parallel = Number(values.parallel)
const { seed, mode, pool } = values
if (pool !== 'starter' && pool !== 'gateway') throw Error('Expected --pool starter or gateway')
const pairs = pool === 'gateway' ? [0, 1, 2, 3].map(gatewayPair) : matchups('starter')
if (mode !== 'economy' && mode !== 'runs' && mode !== 'random') throw Error('Unknown workload')
if (![games, warmup, parallel].every(Number.isSafeInteger) || games < 1 || warmup < 0 || parallel < 1)
  throw Error('Expected positive --games and --parallel, and nonnegative --warmup')
run(warmup, seed, parallel, mode)
const result = run(games, seed, parallel, mode)
const workload = { games, warmup, seed, parallel, pairs, mode, result }
if (values.output) writeFileSync(values.output, JSON.stringify(workload) + '\n')
console.log(JSON.stringify(values.output ? result : workload))
