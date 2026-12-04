import { readFileSync } from 'node:fs'
import type { Client } from 'pg'
import type { Release, ReleaseInfo, ReleaseNotes } from '../protocol.ts'
import { releaseNumber } from '../version.ts'

// Assign a new ID and replace the highlights when publishing player-facing
// changes. Rebuilding the same edition only adds a build stamp.
const notesId = 'prepare-a-response'
const notes: ReleaseNotes = {
  title: 'Prepare a response',
  changes: [
    'While your opponent decides, choose Prepare to line up one paid ability, rez or pass in private. You can change or cancel it.',
    'As the Corp, choose whether to rez the next ice while the Runner decides whether to continue. Jacking out clears your choice.',
    'As the Runner, prepare a draw before the Corp turn or choose Ask on rez to pause only if that ice comes up.',
    'Your opponent keeps priority. If they make a play first, you won’t spend anything automatically.',
  ],
}

export async function recordRelease(db: Client, release: Release, notesId: string): Promise<Release[]> {
  const { number, commit, notes } = release
  // Both number and notes_id are unique. Only the first build to go live
  // with these notes publishes them, even when replicas start together.
  const published = await db.query(`
    INSERT INTO game_releases(number, commit_sha, notes, notes_id) VALUES ($1, $2, $3, $4)
    ON CONFLICT DO NOTHING`, [number, commit, notes, notesId])
  if (!published.rowCount) {
    // A new build using a published ID gets a stamp. A restart keeps its row.
    await db.query(`
      INSERT INTO game_releases(number, commit_sha, notes) VALUES ($1, $2, '{"title":"","changes":[]}')
      ON CONFLICT (number) DO NOTHING`, [number, commit])
  }
  const { rows } = await db.query<{
    number: string; commit_sha: string; notes: ReleaseNotes; first_live: Date
  }>(`SELECT number, commit_sha, notes, first_live FROM game_releases
      WHERE number <= $1 ORDER BY number DESC LIMIT 8`, [number])
  if (rows[0]?.commit_sha !== commit) throw Error('Build number reused for a different commit')
  return rows.map(row => ({
    number: Number(row.number), commit: row.commit_sha, notes: row.notes, firstLive: row.first_live.getTime(),
  }))
}

// Called once after the socket starts listening. Local games don't require
// a release ledger; their start time is explicitly labeled as such.
export async function servingRelease(db?: Client): Promise<ReleaseInfo> {
  const commit = process.env.GAME_COMMIT_SHA ?? ''
  if (commit && !/^[0-9a-f]{40}$/.test(commit)) throw Error('Invalid GAME_COMMIT_SHA')
  const current = { number: releaseNumber, commit, notes }
  const started = Date.now()
  const browser = JSON.parse(readFileSync(new URL('../public/manifest.json', import.meta.url), 'utf8')).browser
  const [live, ...earlier] = db && releaseNumber ? await recordRelease(db, current, notesId) : [current]
  return { live, earlier, started, browser }
}
