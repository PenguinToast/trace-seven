import { readFileSync } from 'node:fs'
import type { Client } from 'pg'
import type { Release, ReleaseInfo, ReleaseNotes } from '../protocol.ts'
import { releaseNumber } from '../version.ts'

// Assign a new ID and replace the highlights when publishing player-facing
// changes. Rebuilding the same edition only adds a build stamp.
const notesId = 'skirmish-saves-replays'
const notes: ReleaseNotes = {
  title: 'Skirmish, saves and replays',
  changes: [
    'In Hard Skirmish, the AI knows your starting decklist. Your hand, deck order and facedown cards stay hidden.',
    'On Hard, the Corp picks ice to counter your breakers and looks for chances to score or win by dealing damage.',
    'On Hard, the Runner saves up for expensive steals and weighs whether an extra access is worth taking a tag.',
    'On Easy and Medium, the Corp leaves room for its next draw. On Medium, the Corp can recover agendas from Archives and the Runner budgets for cards it has seen.',
    'When a card blocks your first run on a remote server, you can see why and continue playing.',
    'The match log now shows when cards return from Archives to HQ, which effects place counters and when you gain extra accesses.',
    'New games can resume mid-effect after an update. Changes to Smart timing apply to later decisions.',
    'Replays keep the original board and result even if card rules change. Older links still open at the right move.',
    'Replay moves show which effect you chose on a revealed card and distinguish giving, taking and removing tags.',
    'Replay files are smaller and skip changes to timing and payment settings.',
    'Open an older replay and export it again to save it in the new format.',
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
