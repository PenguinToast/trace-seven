// Compare complete games, including policy calls, against a second game/ checkout.
// BASELINE=/path/to/game ./with-bun bun bench/hardTiming.mjs both 40 trial
// Run old, engine, corp, runner or both on the same deals. Set EXPANDED to a
// local expanded.json for Unlimited and Reboot, and SMART=1 for automatic timing.
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { matchups } from './neural/decks.ts'
import { policyRoll } from '../policyRoll.ts'

const [mode, count = '40', seed = 'hard-timing', offset = '0'] = process.argv.slice(2)
const n = Number(count), start = Number(offset)
if (!['old', 'engine', 'corp', 'runner', 'both'].includes(mode) || !process.env.BASELINE ||
    !Number.isSafeInteger(n) || n < 1 || !Number.isSafeInteger(start) || start < 0)
  throw Error('Set BASELINE to a game directory and give mode, game count, seed and starting index.')
const file = (name, current) => current ? new URL('../' + name, import.meta.url).href :
  pathToFileURL(resolve(process.env.BASELINE, name)).href
const { Match } = await import(file('engine.ts', mode !== 'old'))
const pilot = {}
for (const side of ['corp', 'runner'])
  pilot[side] = (await import(file('ai.ts', mode === 'both' || mode === side))).choose

const expanded = process.env.EXPANDED && JSON.parse(readFileSync(process.env.EXPANDED, 'utf8'))
const pools = expanded ? ['unlimited', 'reboot', 'standard', 'open'] : ['standard', 'open']
const pairs = { standard: matchups('standard'), open: matchups('open') }
const timing = process.env.SMART === '1' ? undefined : { corp: { manualWindows: true }, runner: { manualWindows: true } }
for (let i = start; i < start + n; i++) {
  const pool = pools[i % pools.length], k = Math.floor(i / pools.length)
  const [cs, rs] = expanded?.[pool] ?? []
  const [corp, runner] = cs ? [cs[(k * 79 + 23) % cs.length], rs[(k * 29 + 13) % rs.length]] :
    pairs[pool][(k * 11 + 7) % pairs[pool].length]
  const lists = { corp: runner.cards, runner: corp.cards }, memory = { corp: {}, runner: {} }
  const deal = seed + '/' + i, moves = []
  const times = { corp: 0, runner: 0, project: 0, apply: 0 }
  const t0 = performance.now()
  const game = new Match(deal, corp, runner, undefined, undefined, false,
    corp.format === runner.format ? corp.format : undefined, timing, 'headless')
  while (!game.winner && moves.length < 3000) {
    const side = game.actingSeat
    const a = performance.now()
    const view = game.project(side)
    const b = performance.now()
    const key = pilot[side](view, 'hard', memory[side], lists[side], true, policyRoll(deal, view, game.decisionNumber))
    const c = performance.now()
    game.apply(side, key)
    times.apply += performance.now() - c
    times.project += b - a
    times[side] += c - b
    moves.push(key)
  }
  console.log(JSON.stringify({ mode, deal, pool, winner: game.winner ?? 'limit', steps: moves.length,
    ms: performance.now() - t0, ...times, trace: createHash('sha256').update(moves.join(' ')).digest('hex') }))
}
