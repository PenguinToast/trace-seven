import type { Client } from 'pg'
import type { PuzzleStats } from '../puzzles/social.ts'

// Pass only editions the viewer can access. Each row represents one
// player across all their attempts, even after the recordings expire.
export async function getPuzzleStats(db: Client, ids: string[]): Promise<Record<string, PuzzleStats>> {
  const stats: Record<string, PuzzleStats> = Object.fromEntries(ids.map(id =>
    [id, { players: 0, solvers: 0, rewinds: 0, restarts: 0 }]))
  if (!ids.length) return stats
  const { rows } = await db.query<PuzzleStats & { id: string }>(`
    SELECT puzzle AS id, count(*)::int AS players, (count(*) FILTER (WHERE solved))::int AS solvers,
           sum(rewinds)::float8 AS rewinds, sum(restarts)::float8 AS restarts
    FROM puzzle_stats WHERE puzzle = ANY($1::text[]) GROUP BY puzzle`, [ids])
  for (const { id, ...counts } of rows) stats[id] = counts
  return stats
}
