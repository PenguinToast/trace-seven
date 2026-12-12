import type { Client } from 'pg'
import { puzzleCommentLimit, puzzleCommentPageSize, puzzleStatsLimit, type PuzzleComments, type PuzzleSummaryStats } from '../puzzles/social.ts'
import { isAdmin } from './adminRole.ts'
import { getPuzzleStats } from './puzzleStats.ts'
import { check, identifier, plain, type Fields } from './validation.ts'

// A saved match grants access to the board, never to a withdrawn discussion.
// Hold the publication steady until a comment mutation commits.
async function publicPuzzles(db: Client, ids: string[], lock = false) {
  const { rows } = await db.query<{ id: string; author: string | null }>(`
    WITH community AS (
      SELECT edition AS id, owner AS author FROM puzzle_drafts
      WHERE edition=ANY($1) AND link_key IS NULL ${lock ? 'FOR SHARE' : ''}
    )
    SELECT id, author FROM community
    UNION ALL SELECT id, NULL FROM puzzle_catalog WHERE id=ANY($1)`, [ids])
  return new Map(rows.map(p => [p.id, p.author]))
}

export async function isPublicPuzzle(db: Client, puzzle: string) {
  return (await publicPuzzles(db, [puzzle])).has(puzzle)
}

export async function puzzleStats(db: Client, input: unknown): Promise<Record<string, PuzzleSummaryStats>> {
  check(Array.isArray(input) && input.length <= puzzleStatsLimit && input.every(identifier))
  const ids = [...(await publicPuzzles(db, input)).keys()]
  if (!ids.length) return {}
  const stats = await getPuzzleStats(db, ids)
  const { rows } = await db.query<{ puzzle: string; count: string }>(
    'SELECT puzzle, count(*) FROM puzzle_comments WHERE puzzle=ANY($1) GROUP BY puzzle', [ids])
  const counts = new Map(rows.map(r => [r.puzzle, Number(r.count)]))
  return Object.fromEntries(ids.map(id => [id, { ...stats[id], comments: counts.get(id) ?? 0 }]))
}

async function discussion(db: Client, puzzle: unknown, lock = false) {
  check(identifier(puzzle))
  const author = (await publicPuzzles(db, [puzzle], lock)).get(puzzle)
  check(author !== undefined, 'This puzzle is no longer available.')
  return { puzzle, author }
}

const commentNumber = (n: unknown) => typeof n === 'number' && Number.isSafeInteger(n) && n > 0

async function canModerate(db: Client, viewer: string | null, author: string | null) {
  return viewer !== null && (viewer === author || await isAdmin(db, viewer))
}

export async function puzzleComments(db: Client, owner: string | null, fields: Fields): Promise<PuzzleComments> {
  const { puzzle, author } = await discussion(db, fields.puzzle)
  const { before } = fields
  check(before === undefined || commentNumber(before))
  const moderate = await canModerate(db, owner, author)
  const { rows } = await db.query<{ n: string; owner: string; name: string; text: string; created_at: Date }>(`
    SELECT c.n, c.owner, a.username AS name, c.text, c.created_at
    FROM puzzle_comments c JOIN accounts a ON c.owner=a.owner
    WHERE c.puzzle=$1 AND c.n<$2 ORDER BY c.n DESC LIMIT $3`,
    [puzzle, before ?? Number.MAX_SAFE_INTEGER, puzzleCommentPageSize + 1])
  return {
    comments: rows.slice(0, puzzleCommentPageSize).map(c => ({
      n: Number(c.n), name: c.name, text: c.text, at: c.created_at.getTime(),
      author: c.owner === author, canDelete: moderate || owner === c.owner,
    })),
    more: rows.length > puzzleCommentPageSize,
  }
}

export async function postPuzzleComment(db: Client, owner: string, fields: Fields) {
  check(typeof fields.text === 'string')
  const text = fields.text.trim()
  check(text.length && plain(text, puzzleCommentLimit, true), 'Enter a message of 1 to 500 characters')
  const { puzzle } = await discussion(db, fields.puzzle, true)
  // Limit bursts per account across all editions and server replicas.
  await db.query("SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':puzzle-comment'), hashtext($1))", [owner])
  const { rowCount } = await db.query(`
    INSERT INTO puzzle_comments(puzzle, owner, text)
    SELECT $1,$2,$3 WHERE (
      SELECT count(*) FROM puzzle_comments WHERE owner=$2 AND created_at > now() - interval '1 minute'
    ) < 5`, [puzzle, owner, text])
  check(rowCount, 'Please wait before posting another comment.')
}

export async function deletePuzzleComment(db: Client, owner: string, fields: Fields) {
  check(commentNumber(fields.n))
  const { puzzle, author } = await discussion(db, fields.puzzle, true)
  const moderate = await canModerate(db, owner, author)
  const { rowCount } = await db.query(
    'DELETE FROM puzzle_comments WHERE puzzle=$1 AND n=$2 AND (owner=$3 OR $4)',
    [puzzle, fields.n, owner, moderate])
  check(rowCount, 'This comment is no longer available.')
}
