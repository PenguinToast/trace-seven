import { isDeepStrictEqual } from 'node:util'
import type { Client } from 'pg'
import { puzzles } from '../puzzles/index.ts'
import type { PublishedPuzzle } from '../puzzles/types.ts'

// Read each request from the shared catalog so an import becomes available
// on every replica. JSON keeps the authored order, including counter keys.
export async function listPuzzles(db: Client): Promise<PublishedPuzzle[]> {
  const { rows } = await db.query<{ definition: PublishedPuzzle }>('SELECT definition FROM puzzle_catalog ORDER BY ordinal')
  return rows.map(r => r.definition).sort((a, b) => a.difficulty - b.difficulty)
}

export async function getPuzzle(db: Client, id: string): Promise<PublishedPuzzle | undefined> {
  const { rows } = await db.query('SELECT definition FROM puzzle_catalog WHERE id=$1', [id])
  return rows[0]?.definition
}

// Only the release owner may revise bundled editorial fields and playback
// captions. Attempts and solves refer to a permanent position and objective.
function position({ title, difficulty, art, intel, hints, insight, moves, ...board }: PublishedPuzzle) {
  return board
}

// Caller owns the transaction. Publish a whole batch or none of it. Keep
// publication order stable for the daily rotation and leave unrelated IDs alone.
async function publish(db: Client, entries: PublishedPuzzle[], bundled: boolean) {
  const ids = entries.map(p => p.id)
  if (new Set(ids).size !== ids.length) throw Error('Duplicate puzzle ID in catalog')
  await db.query('LOCK TABLE puzzle_catalog IN SHARE ROW EXCLUSIVE MODE')
  const { rows } = await db.query<{ id: string; definition: PublishedPuzzle; bundled: boolean }>(
    'SELECT * FROM puzzle_catalog WHERE id = ANY($1::text[])', [ids])
  const existing = new Map(rows.map(row => [row.id, row]))
  const additions: PublishedPuzzle[] = []
  for (const p of entries) {
    const row = existing.get(p.id)
    if (!row) {
      additions.push(p)
      continue
    }
    if (isDeepStrictEqual(p, row.definition)) continue
    if (!bundled || !row.bundled || !isDeepStrictEqual(position(p), position(row.definition)))
      throw Error('Already published a different puzzle as ' + p.id + '. Use a new ID.')
    await db.query('UPDATE puzzle_catalog SET definition=$2 WHERE id=$1', [p.id, JSON.stringify(p)])
  }
  if (additions.length) await db.query(`
    INSERT INTO puzzle_catalog (id, bundled, definition)
    SELECT value->>'id', $2, value FROM json_array_elements($1::json) WITH ORDINALITY ORDER BY ordinality`,
    [JSON.stringify(additions), bundled])
  return additions.length
}

export const seedPuzzles = (db: Client) => publish(db, puzzles, true)

export async function importPuzzles(db: Client, input: unknown, ignored?: Set<string>) {
  const { checkPuzzles } = await import('./puzzleValidation.ts')
  const entries = checkPuzzles(input, ignored)
  await db.query('BEGIN')
  try {
    const added = await publish(db, entries, false)
    await db.query('COMMIT')
    return added
  } catch (error) {
    await db.query('ROLLBACK')
    throw error
  }
}
