import { readFileSync } from 'node:fs'
import type { Client } from 'pg'
import type { Release, ReleaseInfo, ReleaseNotes } from '../protocol.ts'
import { releaseNumber } from '../version.ts'
import catalog from './releaseNotes.json' with { type: 'json' }

type Change = ReleaseNotes & { id: string; supersedes?: string | string[] }
type Build = Pick<Release, 'number' | 'commit'>
type Row = { number: string; commit_sha: string; notes: ReleaseNotes; first_live: Date }

// Only the first entry could also ship from the last single-edition build.
// Namespace every later ID so a legacy slug cannot silently hide a new change.
const ledgerId = (id: string) => id === catalog[0].id ? id : 'change:' + id
const supersededIds = ({ supersedes }: Change) => typeof supersedes === 'string' ? [supersedes] : supersedes ?? []
const releaseNotes = catalog.map((entry: Change) => ({
  ...entry, id: ledgerId(entry.id), supersedes: supersededIds(entry).map(ledgerId),
}))

function highlights(entries: Change[]): ReleaseNotes {
  // Hide outdated text only when both entries ship together. Claim every
  // pending ID so a rollback cannot publish the older wording again.
  const superseded = new Set(entries.flatMap(supersededIds))
  const visible = entries.filter(entry => !superseded.has(entry.id))
  return {
    title: visible.length > 1 ? 'Highlights' : visible[0]?.title ?? '',
    changes: visible.flatMap(entry => entry.changes),
  }
}

export async function recordRelease(db: Client, { number, commit }: Build, entries: Change[]): Promise<Release[]> {
  // Serialize the first bind across replicas and builds. A failed transaction
  // must leave both the build number and all its highlights available.
  await db.query('BEGIN')
  try {
    await db.query("SELECT pg_advisory_xact_lock(hashtext('netrunner-releases'), hashtext(current_schema()))")
    // A previous runtime can still publish a legacy ID after migration 11.
    const published = await db.query<{ change_id: string }>(`
      SELECT change_id FROM game_release_changes
      UNION ALL SELECT notes_id FROM game_releases WHERE notes_id IS NOT NULL`)
    const seen = new Set(published.rows.map(row => row.change_id))
    const pending = entries.filter(entry => !seen.has(entry.id))
    // Keep the first ID visible to a legacy binary during rollback. A restart
    // never acquires new entries, even if a different catalog was supplied.
    const inserted = await db.query(`
      INSERT INTO game_releases(number, commit_sha, notes, notes_id) VALUES ($1, $2, $3, $4)
      ON CONFLICT (number) DO NOTHING`, [number, commit, highlights(pending), pending[0]?.id ?? null])
    if (inserted.rowCount && pending.length) {
      await db.query(`INSERT INTO game_release_changes(change_id, number)
        SELECT unnest($1::text[]), $2`, [pending.map(entry => entry.id), number])
    }
    await db.query('COMMIT')
  } catch (error) {
    await db.query('ROLLBACK')
    throw error
  }

  const { rows } = await db.query<Row>(`
    SELECT number, commit_sha, notes, first_live FROM game_releases
    WHERE number <= $1 ORDER BY number DESC LIMIT 8`, [number])
  if (rows[0]?.commit_sha !== commit) throw Error('Build number reused for a different commit')
  // Keep the latest highlights reachable even after a long run of maintenance.
  if (rows.length === 8 && !rows.some(row => row.notes.changes.length)) {
    const older = await db.query<Row>(`
      SELECT number, commit_sha, notes, first_live FROM game_releases
      WHERE number < $1 AND jsonb_array_length(notes->'changes') > 0
      ORDER BY number DESC LIMIT 1`, [rows[7].number])
    if (older.rows.length) rows[7] = older.rows[0]
  }
  return rows.map(row => ({
    number: Number(row.number), commit: row.commit_sha, notes: row.notes, firstLive: row.first_live.getTime(),
  }))
}

// Called once after the socket binds, before readiness. A local game previews
// the newest entry without claiming it or needing a production release ledger.
export async function servingRelease(db?: Client): Promise<ReleaseInfo> {
  const commit = process.env.GAME_COMMIT_SHA ?? ''
  if (commit && !/^[0-9a-f]{40}$/.test(commit)) throw Error('Invalid GAME_COMMIT_SHA')
  const build = { number: releaseNumber, commit }
  const started = Date.now()
  const browser = JSON.parse(readFileSync(new URL('../public/manifest.json', import.meta.url), 'utf8')).browser
  const [live, ...earlier] = db && releaseNumber
    ? await recordRelease(db, build, releaseNotes)
    : [{ ...build, notes: highlights(releaseNotes.slice(-1)) }]
  return { live, earlier, started, browser }
}
