import type { Client } from 'pg'
import type { PuzzleStats } from '../puzzles/social.ts'

// Pass only editions the viewer can access. Each retained result keeps
// its solve through rewinds and replay expiry. Multiple attempts by the
// same owner contribute only one player and at most one solver.
export async function getPuzzleStats(db: Client, ids: string[]): Promise<Record<string, PuzzleStats>> {
  const stats: Record<string, PuzzleStats> = Object.fromEntries(ids.map(id =>
    [id, { players: 0, solvers: 0, rewinds: 0, restarts: 0 }]))
  if (!ids.length) return stats
  // Sign-up keeps the guest's seat owner and removes the expiry date.
  // Exclude expired guest games even while they await physical deletion.
  const { rows } = await db.query<PuzzleStats & { id: string }>(`
    SELECT m.puzzle_id AS id, count(DISTINCT m.owner)::int AS players,
           (count(DISTINCT m.owner) FILTER (WHERE g.solved))::int AS solvers,
           coalesce(sum(g."puzzleRewinds"), 0)::float8 AS rewinds,
           coalesce(sum(g."puzzleRestarts"), 0)::float8 AS restarts
    FROM (SELECT puzzle_id, data, CASE WHEN c = 'AI' THEN r ELSE c END AS owner
          FROM matches WHERE puzzle_id = ANY($1::text[])) m
    CROSS JOIN LATERAL json_to_record(m.data::json) AS g(
      revision int, solved boolean, "guestExpiresAt" bigint, "puzzleRewinds" int, "puzzleRestarts" int)
    WHERE (g."guestExpiresAt" IS NULL OR g."guestExpiresAt" > $2) AND (g.revision > 0 OR g.solved)
    GROUP BY m.puzzle_id`, [ids, Date.now()])
  for (const { id, ...counts } of rows) stats[id] = counts
  return stats
}
