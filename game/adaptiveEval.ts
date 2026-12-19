// Play independent series with a fresh estimate for each pairing and player.
// BASELINE supplies the simulated player. CONTROL supplies a previous opponent.
import { resolve } from 'node:path'
import { choose, type Memory } from './ai.ts'
import type { Skill } from './ai/adaptive.ts'
import { Match } from './engine.ts'
import { policyRoll } from './policyRoll.ts'
import { constructedPairs, library, sparringPool } from './lists.ts'
import { levels, sides } from './protocol.ts'
import type { Side } from './types.ts'

const proxy: typeof choose = process.env.BASELINE ? (await import(resolve(process.env.BASELINE))).choose : choose
const policy: typeof import('./ai/adaptive.ts') & { chooseTier?: typeof choose } = process.env.CONTROL
  ? await import(resolve(process.env.CONTROL)) : await import('./ai/adaptive.ts')
const opponent = policy.chooseTier ?? choose
const series = Number(process.argv[2] ?? 1)
const games = Number(process.env.GAMES ?? 6)
if (![series, games].every(n => Number.isSafeInteger(n) && n > 0)) throw Error('Expected positive series and game counts')
const prefix = process.argv[3] ?? 'adaptive'
const pool = process.env.SPARRING_SET ?? 'advanced'
const pairs = constructedPairs(sparringPool(pool))
const csv = (fields: (string | number)[]) => console.log(fields.join(','))
csv(['pool', 'player', 'level', 'bot', 'corp', 'runner', 'series', 'game', 'winner', 'reason', 'corp_points', 'runner_points', 'start', 'end', 'changes', 'turns'])
for (const side of sides) for (const level of levels) {
  if (process.env.SIDE && side !== process.env.SIDE) continue
  if (process.env.LEVEL && !process.env.LEVEL.split(' ').includes(level)) continue
  for (const bot of (process.env.MODES ?? 'adaptive results medium').split(' ')) {
    for (const [c, r] of pairs) for (let n = 0; n < series; n++) {
      let prior: Skill | undefined
      for (let i = 0; i < games; i++) {
        const seed = [prefix, c, r, n, i].join('-')
        const g = new Match(seed, library[c], library[r])
        const memory: Record<Side, Memory> = { runner: {}, corp: {} }
        const state = policy.startAdaptive(prior, side)
        if (!['adaptive', 'results'].includes(bot)) {
          state.tier = bot === 'medium' ? 1 : Number(bot)
          if (!Number.isInteger(state.tier * 2) || state.tier < (side === 'runner' ? -1 : 0) || state.tier > 2)
            throw Error('Invalid opponent tier for player ' + side + ': ' + bot)
        }
        const start = state.tier
        let changes = 0
        for (let decision = 0; !g.winner; decision++) {
          if (decision === 4000) throw Error('Stalled ' + seed)
          const s = g.actingSeat, v = g.project(s)
          const roll = policyRoll(seed, v, g.decisionNumber, process.env.AI_SALT)
          const key = s === side
            ? proxy(v, level, memory[s], undefined, true, roll)
            : opponent(v, state.tier, memory[s], undefined, true, roll)
          g.apply(s, key)
          if (bot === 'adaptive') {
            if (s === side) policy.observePlayer(state, v, key)
            if (v.active === side && g.active !== side) {
              const tier = state.tier
              policy.startOpponentTurn(state, side)
              if (state.tier !== tier) changes++
            }
          }
        }
        csv([pool, side, level, bot, c, r, n, i + 1, g.winner, g.reason!, g.corp.points, g.runner.points, start, state.tier, changes, g.turn])
        if (bot === 'adaptive' || bot === 'results') prior = policy.nextSkill(state, side === g.winner, side)
      }
    }
  }
}
