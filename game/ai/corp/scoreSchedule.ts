import { cardHints } from '../../registry.ts'
import type { Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, left, spec } from '../shared.ts'
import { incomeOnAdvance } from './scoring.ts'

export const scoreIncome = (f: Face) => f.id === 'offworld_office' ? 7 : f.id === 'greenmail' ? 2 : 0

// A funding estimate, conditional on keeping the room. Turn 0 is now.
// Treat unrezzed ice as a liability once, independent of when the Runner
// makes the Corp pay. Never count future draws as tools or as income.
export type ScoreWindow = {
  agenda: Face
  install: number
  score: number
  exposedCounters: number
  bankAtInstall: number
  bankAfterScore: number
  points: number
}
export function regularAgenda(f: Face) {
  const hint = cardHints[f.id!]
  return spec(f).type === 'agenda' && left(f) >= 3 && left(f) <= 5 && !counters(f) &&
    !hint?.advancement && !hint?.scoreTrashInstalled && !hint?.drawForAgenda
}

// The separate tactical planner prices accelerators and same-turn wins.
// Here use basic advances, spare clicks for income and at most one
// intervening Runner turn per install. Preserve the three-click disguise.
export function scoreSchedule(x: Context, order: Face[], rez: number): ScoreWindow[] {
  const c = x.v.corp
  let turn = 0, credits = c.credits, clicks = c.clicks, deck = c.deck, points = c.points
  const windows: ScoreWindow[] = []
  const refund = incomeOnAdvance(x)
  for (const f of order) {
    const now = Math.max(0, left(f) - 3)
    const value = spec(f).points ?? 0
    const wins = points + value >= c.goal
    const forced = f.id === 'midnight_3_arcology' && !wins ? 3 : 0
    while (turn < 5 && deck >= forced + 1) {
      const spare = clicks - 1 - now, available = credits + spare
      const bankAtInstall = available - now + (now ? refund : 0)
      const money = bankAtInstall - rez
      if (spare >= 0 && (!now || available >= 1) && money >= 1 && money + (now ? 0 : refund) >= 3) {
        credits = money - 3 + (now ? 0 : refund) + scoreIncome(f)
        points += value
        deck -= forced + 1
        windows.push({ agenda: f, install: turn, score: ++turn, exposedCounters: now, bankAtInstall,
          bankAfterScore: credits, points })
        clicks = Number(f.id === 'melies_city_luxury_line')
        rez = 0
        break
      }
      credits += clicks
      clicks = 3
      deck--
      turn++
    }
    if (windows.at(-1)?.agenda !== f || wins) break
  }
  return windows
}
