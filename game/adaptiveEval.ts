// Compare Adaptive with a fixed Operator and a results-only adjustment. Each proxy
// player starts fresh, then plays six games in the same seat and matchup.
import { resolve } from 'node:path'
import { choose, type Memory } from './ai.ts'
import { nextSkill, observePlayer, startAdaptive, startOpponentTurn, type Skill } from './ai/adaptive.ts'
import { Match } from './engine.ts'
import { constructedPairs, library, sparringPool } from './lists.ts'
import { levels, sides } from './protocol.ts'
import type { Side } from './types.ts'

const proxy: typeof choose = process.env.BASELINE ? (await import(resolve(process.env.BASELINE))).choose : choose
const series = Number(process.argv[2] ?? 1)
if (!Number.isSafeInteger(series) || series < 1) throw Error('Expected a positive number of series')
const prefix = process.argv[3] ?? 'adaptive'
const pairs = constructedPairs(sparringPool(process.env.SPARRING_SET ?? 'advanced'))
const csv = (fields: (string | number)[]) => console.log(fields.join(','))
csv(['player', 'level', 'bot', 'game', 'deals', 'player_wins', 'both_four', 'end_easy', 'end_medium', 'end_hard', 'changes'])
for (const side of sides) for (const level of levels) for (const bot of ['adaptive', 'results', 'medium']) {
  const rows = Array.from({ length: 6 }, () => ({ wins: 0, both: 0, end: [0, 0, 0], changes: 0 }))
  for (const [c, r] of pairs) for (let n = 0; n < series; n++) {
    let prior: Skill | undefined
    for (const [i, row] of rows.entries()) {
      const seed = [prefix, c, r, n, i].join('-')
      const g = new Match(seed, library[c], library[r])
      const memory: Record<Side, Memory> = { runner: {}, corp: {} }
      const state = startAdaptive(prior)
      for (let decision = 0; !g.winner; decision++) {
        if (decision === 4000) throw Error('Stalled ' + seed)
        const s = g.actingSeat, v = g.project(s)
        const key = s === side
          ? proxy(v, level, memory[s])
          : choose(v, levels[state.tier], memory[s])
        g.apply(s, key)
        if (bot === 'adaptive') {
          if (s === side) observePlayer(state, v, key)
          if (v.active === side && g.active !== side) {
            const tier = state.tier
            startOpponentTurn(state)
            if (state.tier !== tier) row.changes++
          }
        }
      }
      const won = side === g.winner
      if (won) row.wins++
      if (Math.min(g.corp.points, g.runner.points) >= 4) row.both++
      row.end[state.tier]++
      if (bot !== 'medium') prior = nextSkill(state, won)
    }
  }
  rows.forEach((row, i) =>
    csv([side, level, bot, i + 1, pairs.length * series, row.wins, row.both, ...row.end, row.changes]))
}
