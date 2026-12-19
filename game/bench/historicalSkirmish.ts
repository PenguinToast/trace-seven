// ./with-bun bun bench/historicalSkirmish.ts 2 historical
// Set BASELINE to an earlier game/ai.ts for paired play against a fixed opponent.
// Select CORP, RUNNER or LEVEL to narrow the run. TRACE=<seed> prints every decision.
// Lists keep the published counts and use today's Unlimited rules and errata.
import { resolve } from 'node:path'
import { decide, type Memory } from '../ai.ts'
import { validate, type Deck } from '../catalog.ts'
import { Match } from '../engine.ts'
import { constructedPairs, library } from '../lists.ts'
import { policyRoll } from '../policyRoll.ts'
import type { Side } from '../types.ts'
import worlds from './historicalWorlds.json' with { type: 'json' }

const rounds = Number(process.argv[2] ?? 1)
if (!Number.isSafeInteger(rounds) || rounds < 1) throw Error('Expected positive rounds per pairing')
const prefix = process.argv[3] ?? 'historical'
const { BASELINE, TRACE, CORP, RUNNER, LEVEL = 'hard', CROSS_ERA } = process.env
if (LEVEL !== 'easy' && LEVEL !== 'medium' && LEVEL !== 'hard') throw Error('Unknown difficulty')
const earlier: typeof decide = BASELINE ? (await import(resolve(BASELINE))).decide : decide
const opponents = CROSS_ERA ? /^worlds26-(02|03|06)-/ : /^original-/
const decks: Record<string, Deck> = Object.assign(
  Object.fromEntries(Object.entries(library).filter(([key]) => opponents.test(key))), worlds,
)
for (const [key, deck] of Object.entries(decks)) {
  const errors = validate(deck)
  if (errors.length) throw Error(key + ': ' + errors.join(', '))
}
const summary = { deals: 0, decisions: 0, longest: 0, corp: 0, runner: 0, exhausted: 0 }
const netWins = { corp: 0, runner: 0 }

for (let round = 0; round < rounds; round++) {
  for (const [corp, runner] of constructedPairs(decks)) {
    if (CROSS_ERA && opponents.test(corp) === opponents.test(runner)) continue
    if ((CORP && corp !== CORP) || (RUNNER && runner !== RUNNER)) continue
    const seed = [prefix, corp, runner, round].join('-')
    if (TRACE && TRACE !== seed) continue
    const play = (pilots: Record<Side, typeof decide>) => {
      const match = new Match(seed, decks[corp], decks[runner])
      const memory: Record<Side, Memory> = { corp: {}, runner: {} }
      let decisions = 0
      const lineup = 'Corp ' + (pilots.corp === decide ? 'current' : 'earlier') +
        ', Runner ' + (pilots.runner === decide ? 'current' : 'earlier')
      if (TRACE) console.log(seed, lineup)
      try {
        while (!match.winner) {
          if (++decisions > 4000) throw Error('Possible stall at ' + seed)
          const seat = match.actingSeat, view = match.project(seat)
          const opponent = LEVEL === 'hard' ? decks[seat === 'corp' ? runner : corp].cards : undefined
          const pick = pilots[seat](view, LEVEL, memory[seat], opponent, true, policyRoll(seed, view, match.decisionNumber))
          if (TRACE) console.log(view.turn, seat, view.phase, view[seat].credits, pick.action.label, pick.reason)
          match.apply(seat, pick.action.key)
        }
      } catch (cause) {
        throw new Error(seed + ' (' + lineup + ') at decision ' + decisions, { cause })
      }
      summary.decisions += decisions
      summary.longest = Math.max(summary.longest, decisions)
      return { winner: match.winner, condition: match.winCondition, turns: match.turn, decisions }
    }

    const both = play({ corp: decide, runner: decide })
    summary.deals++
    if (both.winner === 'corp' || both.winner === 'runner') summary[both.winner]++
    if (both.condition === 'exhaustion') summary.exhausted++
    if (BASELINE) {
      const old = play({ corp: earlier, runner: earlier })
      const newCorp = play({ corp: decide, runner: earlier })
      const newRunner = play({ corp: earlier, runner: decide })
      netWins.corp += Number(newCorp.winner === 'corp') - Number(old.winner === 'corp')
      netWins.runner += Number(newRunner.winner === 'runner') - Number(old.winner === 'runner')
      console.log(JSON.stringify({ seed, corp, runner, both, old, newCorp, newRunner }))
    } else console.log(JSON.stringify({ seed, corp, runner, both }))
  }
}
if (!summary.deals) throw Error('No matching deals')
console.log(JSON.stringify({ ...summary, ...(BASELINE && { netWins }) }))
