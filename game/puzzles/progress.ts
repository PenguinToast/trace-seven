import { guestExpired, openExpired, replayExpired, type Brief } from '../protocol.ts'
import type { Puzzle } from './types.ts'

export const dayMs = 86400000
export const utcDay = (time = Date.now()) => Math.floor(time / dayMs)

// Rotate within each pool before repeating a position. Open on alternate
// sides, switch for the second puzzle and finish on Advanced or Expert.
export function dailyThree<T extends Pick<Puzzle, 'side' | 'difficulty'>>(puzzles: T[], day: number) {
  const first = day % 2 ? 'corp' : 'runner'
  const round = Math.floor(day / 2)
  const pick = (pool: T[]) => pool[round % pool.length]
  return [
    pick(puzzles.filter(p => p.difficulty === 1 && p.side === first)),
    pick(puzzles.filter(p => p.difficulty === 2 && p.side !== first)),
    pick(puzzles.filter(p => p.difficulty === (day % 2 ? 4 : 3))),
  ]
}

export function puzzleProgress(games: Brief[], day: number) {
  const done = new Set<string>()
  const today = new Set<string>()
  const attempts = new Map<string, Brief>()
  for (const g of games) {
    if (!g.puzzle || guestExpired(g)) continue
    if (g.solved) done.add(g.puzzle)
    if (g.puzzleSolvedAt && utcDay(g.puzzleSolvedAt) === day) today.add(g.puzzle)
    if (!openExpired(g) && !replayExpired(g) && !attempts.has(g.puzzle)) attempts.set(g.puzzle, g)
  }
  function status(p: Pick<Puzzle, 'id'>) {
    if (done.has(p.id)) return 'solved'
    const attempt = attempts.get(p.id)
    return !attempt ? 'new' : attempt.winner ? 'retry' : 'live'
  }
  return { done, today, status }
}
