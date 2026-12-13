import { puzzleIntelFacts, type IntelFact } from './intel.ts'
import { puzzleDecks } from './setup.ts'
import type { Puzzle } from './types.ts'

export type PuzzleListing = Pick<Puzzle,
  'id' | 'title' | 'side' | 'active' | 'difficulty' | 'art' | 'clicks' | 'turns' | 'target' | 'hints' | 'insight'
> & {
  cards: string[]
  intel: IntelFact[]
  plans?: number
}

// Search and card links need the names, but only authored intel should reveal
// locations, counts or order. Keep the setup and winning line on the server.
export function puzzleListing(p: Puzzle): PuzzleListing {
  const { id, title, side, difficulty, art, clicks, turns, target, hints, insight } = p
  const { corp, runner } = puzzleDecks(p)
  const ids = [corp.identity, runner.identity, ...Object.keys(corp.cards), ...Object.keys(runner.cards)]
  return {
    id, title, side, ...(p.active && { active: p.active }), difficulty, art, clicks, turns, target, hints, insight,
    cards: [...new Set(ids)].sort(),
    intel: puzzleIntelFacts(p),
  }
}
