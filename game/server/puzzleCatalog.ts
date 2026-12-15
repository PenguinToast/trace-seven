import { isDeepStrictEqual } from 'node:util'
import type { Client } from 'pg'
import { isCommunityPuzzle } from '../puzzles/author.ts'
import { puzzleListing } from '../puzzles/listing.ts'
import type { PublishedPuzzle, Puzzle } from '../puzzles/types.ts'
import { catalogSolution, migrateSolution } from './puzzleSolution.ts'

// The library can announce multiple plans without exposing any moves.
export const privatePuzzleFields = ['moves', 'replies', 'preferWhen', 'decisions', 'defense', 'alternatives']

export function puzzleSummary(position: Puzzle, alternatives?: number | null) {
  return { ...puzzleListing(position), ...(alternatives ? { plans: alternatives + 1 } : {}) }
}

export async function listPuzzles(db: Client) {
  const { rows } = await db.query<{ position: Puzzle; alternatives: number | null }>(`
    SELECT definition - $1::text[] AS position,
           jsonb_array_length(definition->'alternatives') AS alternatives
    FROM puzzle_catalog ORDER BY ordinal`, [privatePuzzleFields])
  return rows.map(({ position, alternatives }) => puzzleSummary(position, alternatives))
    .sort((a, b) => a.difficulty - b.difficulty)
}

export async function getPuzzle(db: Client, id: string): Promise<PublishedPuzzle | undefined> {
  const { rows } = await db.query('SELECT definition FROM puzzle_catalog WHERE id=$1', [id])
  return rows[0] && catalogSolution(rows[0].definition)
}

// IDs are permanent. Two authors publishing the same ID concurrently
// cannot replace each other's position or invalidate existing solves.
export async function importPuzzle(db: Client, input: unknown, ignored?: Set<string>) {
  const { checkPuzzle } = await import('./puzzleValidation.ts')
  const p = migrateSolution(checkPuzzle(input, ignored))
  if (isCommunityPuzzle(p.id)) throw Error('IDs of the form user-<UUID> are reserved for community puzzles.')
  const { rowCount } = await db.query(`
    INSERT INTO puzzle_catalog (id, definition) VALUES ($1, $2)
    ON CONFLICT (id) DO NOTHING`, [p.id, JSON.stringify(p)])
  if (rowCount) return true
  if (!isDeepStrictEqual(p, await getPuzzle(db, p.id)))
    throw Error('Already published a different puzzle as ' + p.id + '. Use a new ID.')
  return false
}
