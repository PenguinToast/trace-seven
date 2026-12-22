import { rival } from '../../protocol.ts'
import type { Face, View } from '../../types.ts'

// Older recorded boards show the counters but have no effect flag.
const ongoing = (f: Face) => !!f.hosted?.length || (f.scoreEffect ?? (f.counters?.agenda ?? 0) > 0)

// The engine appends cards as they enter a score area. Keep that history
// intact, and preserve newest-first order within each group.
export const orderedScores = (pile: Face[]) =>
  [...pile].reverse().sort((a, b) => Number(ongoing(b)) - Number(ongoing(a)))

export function scoreOrder(v: View, slots: number, ready: Set<string>, chosen?: Face) {
  const piles = { corp: orderedScores(v.corp.scored), runner: orderedScores(v.runner.scored) }
  const mine = piles[v.side], theirs = piles[rival(v.side)]
  const candidates: Face[] = []
  for (let i = 0; i < Math.max(mine.length, theirs.length); i++) {
    if (mine[i]) candidates.push(mine[i])
    if (theirs[i]) candidates.push(theirs[i])
  }
  // Share space on ties. A selection or legal play can take a scarce
  // slot without reshuffling the display every time priority changes.
  const priority = (f: Face) =>
    f.uid === chosen?.uid ? 4 : (ready.has(f.uid) ? 2 : 0) + Number(ongoing(f))
  const visible = new Set(candidates.sort((a, b) => priority(b) - priority(a)).slice(0, slots))
  return { piles, visible }
}
