import { readFileSync } from 'node:fs'
import type { Client } from 'pg'
import type { Release, ReleaseInfo, ReleaseNotes } from '../protocol.ts'
import { releaseNumber } from '../version.ts'

// Assign a new ID and replace the highlights when publishing player-facing
// changes. Rebuilding the same edition only adds a build stamp.
const notesId = 'board-and-card-audit'
const notes: ReleaseNotes = {
  title: 'Guided tables and clearer card choices',
  changes: [
    'The first two lessons start with your hand and the scores. Clicks, credits, servers and ice appear as you need them.',
    'When you reorder cards, you can see their positions and the order you’ve chosen. On landscape phones, the controls stay beside the list.',
    'Corrected the subroutine text on Starlit Knight and Winchester, and when Banner protects a run. Biawak now labels the option to end the run.',
    'Cards such as Neurospike can be played without a useful effect. Check the warning in the card’s options before spending a click.',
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
  // A fresh standalone checkout can run the server tests without building UI assets.
  let browser: string | undefined
  try {
    browser = JSON.parse(readFileSync(new URL('../public/manifest.json', import.meta.url), 'utf8')).browser
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== 'ENOENT') throw error
  }
  const [live, ...earlier] = db && releaseNumber ? await recordRelease(db, current, notesId) : [current]
  return { live, earlier, started, browser }
}
