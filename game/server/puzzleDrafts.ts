import { randomBytes, randomUUID } from 'node:crypto'
import { isDeepStrictEqual } from 'node:util'
import type { Client } from 'pg'
import { communityPageSize, isCommunityPuzzle, type CommunityPuzzle, type DraftSummary, type PuzzleDraft } from '../puzzles/author.ts'
import type { PublishedPuzzle, Puzzle } from '../puzzles/types.ts'
import { privatePuzzleFields, puzzleSummary } from './puzzleCatalog.ts'
import { checkAuthoredSolution, validateDraft } from './puzzleValidation.ts'
import { migrateSolution } from './puzzleSolution.ts'
import { check, identifier, Invalid, type Fields } from './validation.ts'

export const draftChanged = 'This draft changed. Reopen it before saving.'
const unavailable = 'This puzzle is no longer available.'
const draftFields = `
  id, revision, updated, definition->>'title' AS title, definition->>'art' AS art,
  definition->>'side' AS side, edition, link_key, definition=published AS current`

type Row = Pick<DraftSummary, 'id' | 'revision' | 'title' | 'side' | 'art'> & {
  updated: Date
  edition: string | null
  link_key: string | null
  current: boolean
}

function summary({ id, revision, updated, title, side, art, edition, link_key, current }: Row): DraftSummary {
  const draft: DraftSummary = { id, revision, updated: updated.getTime(), title, side, art }
  if (edition) draft.publication = link_key
    ? { id: edition, visibility: 'link', key: link_key, current }
    : { id: edition, visibility: 'public', current }
  return draft
}

export async function listDrafts(db: Client, owner: string) {
  const { rows } = await db.query<Row>(`SELECT ${draftFields} FROM puzzle_drafts
    WHERE owner=$1 ORDER BY updated DESC, id`, [owner])
  return rows.map(summary)
}

async function loadDraft(db: Client, owner: string, id: unknown, lock = false): Promise<PuzzleDraft> {
  check(identifier(id))
  const { rows } = await db.query<Row & { definition: PublishedPuzzle }>(
    `SELECT ${draftFields}, definition FROM puzzle_drafts WHERE id=$1 AND owner=$2${lock ? ' FOR UPDATE' : ''}`, [id, owner])
  check(rows[0], unavailable)
  return { ...summary(rows[0]), puzzle: rows[0].definition }
}

export async function getDraft(db: Client, owner: string, id: unknown): Promise<PuzzleDraft> {
  const draft = await loadDraft(db, owner, id)
  return { ...draft, puzzle: migrateSolution(draft.puzzle, true) }
}

// A receipt stores only the address and revision. Never replay a revoked
// capability, and always authenticate the owner before returning a retry.
export async function confirmedDraft(db: Client, owner: string, receipt: Pick<DraftSummary, 'id' | 'revision'>) {
  const { puzzle, ...value } = await loadDraft(db, owner, receipt.id)
  check(value.revision === receipt.revision, draftChanged)
  return value
}

// All mutations run in the command transaction. Check revisions under lock
// so a second tab cannot silently overwrite edits or publish a stale draft.
async function editable(db: Client, owner: string, p: Fields) {
  const draft = await loadDraft(db, owner, p.draft, true)
  check(p.revision === draft.revision, draftChanged)
  return draft
}

export async function saveDraft(db: Client, owner: string, p: Fields) {
  const puzzle = validateDraft(p.puzzle)
  if (p.draft === undefined) {
    check(p.revision === undefined)
    await db.query("SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':drafts'), hashtext($1))", [owner])
    const { rows } = await db.query<Row>(`
      INSERT INTO puzzle_drafts (id, owner, definition) SELECT $1,$2,$3
      WHERE (SELECT count(*) FROM puzzle_drafts WHERE owner=$2)<100 RETURNING ${draftFields}`,
      [randomUUID(), owner, JSON.stringify(puzzle)])
    check(rows[0], 'You have 100 puzzles. Delete one to save a new puzzle.')
    return summary(rows[0])
  }
  const draft = await editable(db, owner, p)
  check(puzzle.id === draft.puzzle.id, 'Invalid puzzle')
  // A client from before pool pins must not silently revert existing lines.
  if (puzzle.solutionPool === undefined && draft.puzzle.solutionPool !== undefined)
    puzzle.solutionPool = draft.puzzle.solutionPool
  // Merely opening and saving a migrated line must not rotate its share link.
  if (draft.publication?.current && draft.puzzle.solutionVersion !== puzzle.solutionVersion &&
      isDeepStrictEqual(puzzle, migrateSolution(draft.puzzle, true))) {
    const { puzzle: _, ...value } = draft
    return value
  }
  const { rows } = await db.query<Row>(`UPDATE puzzle_drafts SET definition=$2,
    revision=revision+1, updated=now() WHERE id=$1 RETURNING ${draftFields}`, [draft.id, JSON.stringify(puzzle)])
  return summary(rows[0])
}

// A retired edition can still be played from a saved attempt. Its
// discussion is no longer reachable and cannot move to another edition.
async function removeDiscussion(db: Client, edition: string) {
  await db.query('DELETE FROM puzzle_comments WHERE puzzle=$1', [edition])
}

export async function deleteDraft(db: Client, owner: string, p: Fields) {
  const { id, publication } = await editable(db, owner, p)
  if (publication) await removeDiscussion(db, publication.id)
  await db.query('DELETE FROM puzzle_drafts WHERE id=$1', [id])
}

export async function publishDraft(db: Client, owner: string, p: Fields) {
  const { visibility } = p
  check(visibility === 'private' || visibility === 'link' || visibility === 'public')
  const { id, puzzle, publication } = await editable(db, owner, p)
  const same = publication?.current ? publication : undefined
  let edition: string | null = null
  let key: string | null = null
  // Revoking access never requires a finished draft. A new edition gets
  // a new address, but the original puzzle ID still determines the deal.
  if (visibility !== 'private') {
    edition = same?.id ?? 'user-' + randomUUID()
    if (visibility === 'link') key = same?.key ?? randomBytes(32).toString('base64url')
    try {
      checkAuthoredSolution(validateDraft(puzzle), edition)
    } catch (error) {
      if (error instanceof Invalid) throw error
      throw new Invalid('Complete the puzzle and record a winning solution before sharing.')
    }
  }
  if (publication && publication.id !== edition) await removeDiscussion(db, publication.id)
  const { rows } = await db.query<Row>(`UPDATE puzzle_drafts SET
    published_at=CASE WHEN $2::text IS NULL THEN NULL
      WHEN edition=$2 AND link_key IS NOT DISTINCT FROM $3::text THEN published_at ELSE now() END,
    published=CASE WHEN $2 IS NULL THEN NULL ELSE definition END, edition=$2, link_key=$3,
    revision=revision+1, updated=now() WHERE id=$1 RETURNING ${draftFields}`, [id, edition, key])
  return summary(rows[0])
}

export type Edition = { definition: PublishedPuzzle; author: string }

export function communityListing(id: string, { definition, author }: Edition, visible: boolean): CommunityPuzzle {
  return { ...puzzleSummary(definition, definition.alternatives?.length), id, author, public: visible }
}

export async function listCommunity(db: Client, before: unknown) {
  check(before === undefined || (typeof before === 'string' && isCommunityPuzzle(before)))
  const { rows } = await db.query<{ edition: string; position: Puzzle; alternatives: number | null; author: string }>(`
    SELECT d.edition, d.published - $3::text[] AS position,
           jsonb_array_length(d.published->'alternatives') AS alternatives, a.username AS author
    FROM puzzle_drafts d JOIN accounts a ON a.owner=d.owner
    WHERE d.edition IS NOT NULL AND d.link_key IS NULL AND
      ($1::text IS NULL OR (d.published_at,d.edition)<(
        SELECT published_at,edition FROM puzzle_drafts WHERE edition=$1 AND link_key IS NULL))
    ORDER BY d.published_at DESC, d.edition DESC LIMIT $2`, [before, communityPageSize, privatePuzzleFields])
  return rows.map(({ edition, position, alternatives, author }) => ({ ...puzzleSummary(position, alternatives), id: edition, author, public: true }))
}

// A match can be dealt against this grant only while holding its share lock.
// Look up by edition, never by the client-chosen ID inside the definition.
export async function readEdition(db: Client, owner: string, id: string, key: unknown, lock: boolean) {
  check(isCommunityPuzzle(id) && (key === undefined || identifier(key)), unavailable)
  const { rows } = await db.query<Edition>(`
    SELECT d.published AS definition, a.username AS author
    FROM puzzle_drafts d JOIN accounts a ON a.owner=d.owner
    WHERE d.edition=$1 AND (d.owner=$2 OR d.link_key IS NULL OR d.link_key=$3)
    ${lock ? 'FOR SHARE OF d' : ''}`, [id, owner, key])
  check(rows[0], unavailable)
  return rows[0]
}

export async function recordEdition(db: Client, match: string, edition: Edition) {
  await db.query('INSERT INTO puzzle_snapshots(match_id, definition, author) VALUES ($1,$2,$3)',
    [match, JSON.stringify(edition.definition), edition.author])
}

// Call only after checking that the requesting player holds a live seat.
export async function matchEdition(db: Client, match: string) {
  const { rows } = await db.query<Edition>('SELECT definition, author FROM puzzle_snapshots WHERE match_id=$1', [match])
  check(rows[0], unavailable)
  return rows[0]
}
