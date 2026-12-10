import catalog from './catalog.json' with { type: 'json' }
import expansion from './expansion.json' with { type: 'json' }
import type { PublishedPuzzle } from './types.ts'

// Release seeds and test fixtures. Players always load the published rows.
export const puzzles = ([...catalog, ...expansion] as PublishedPuzzle[])
  .sort((a, b) => a.difficulty - b.difficulty)
export const findPuzzle = (id: string) => puzzles.find(p => p.id === id)
