import { isDeepStrictEqual } from 'node:util'
import type { Client } from 'pg'
import { puzzleListing } from '../puzzles/listing.ts'
import type { PublishedPuzzle, Puzzle } from '../puzzles/types.ts'

// The library needs the disclosed facts and searchable cards. Only a
// single-puzzle lookup needs the demonstration and original JSON order.
export async function listPuzzles(db: Client) {
  const { rows } = await db.query<{ position: Puzzle }>(
    "SELECT definition::jsonb - 'moves' AS position FROM puzzle_catalog ORDER BY ordinal")
  return rows.map(r => puzzleListing(r.position)).sort((a, b) => a.difficulty - b.difficulty)
}

export async function getPuzzle(db: Client, id: string): Promise<PublishedPuzzle | undefined> {
  const { rows } = await db.query('SELECT definition FROM puzzle_catalog WHERE id=$1', [id])
  return rows[0]?.definition
}

// IDs are permanent. Two authors publishing the same ID concurrently
// cannot replace each other's position or invalidate existing solves.
export async function importPuzzle(db: Client, input: unknown, ignored?: Set<string>) {
  const { checkPuzzle } = await import('./puzzleValidation.ts')
  const p = checkPuzzle(input, ignored)
  const { rowCount } = await db.query(`
    INSERT INTO puzzle_catalog (id, bundled, definition) VALUES ($1, false, $2)
    ON CONFLICT (id) DO NOTHING`, [p.id, JSON.stringify(p)])
  if (rowCount) return true
  if (!isDeepStrictEqual(p, await getPuzzle(db, p.id)))
    throw Error('Already published a different puzzle as ' + p.id + '. Use a new ID.')
  return false
}
