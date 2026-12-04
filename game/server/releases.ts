import { readFileSync } from 'node:fs'
import type { Client } from 'pg'
import type { Release, ReleaseInfo, ReleaseNotes } from '../protocol.ts'
import { releaseNumber } from '../version.ts'

// Assign a new ID and replace the highlights when publishing player-facing
// changes. Rebuilding the same edition only adds a build stamp.
const notesId = 'named-rooms-and-diagonal-sweep'
const notes: ReleaseNotes = {
  title: 'Named rooms and smoother scenes',
  changes: [
    'Name a public or invite-only room when you create it. Look for the same name in Multiplayer and Match history.',
    'A diagonal sweep of light reveals each new scene on the home screen. You can switch again or start playing while the art loads.',
    'Follow trains around the viaduct and through the Underway. Watch clouds roll past the Beanstalk lift and boats leave wakes on the river.',
    'On the Puzzles cover, a brass key turns and snaps into the box. Four plates slide apart and light runs through the maze.',
    'Look for the trolleybus approaching through the rain and the earring swinging from Luz’s fingers in Campaign.',
    'Rez ice as the Corp to see its stripes peel away. The Runner still sees the card flip.',
    'Compare kits and contacts at Heist debrief, then watch rewards and Overdrive prints appear as you scroll.',
    'Identity portraits fade in as they load. A quick sweep follows your selection as you switch decks, browse puzzles or turn to another chapter.',
    'In multiplayer, switch sides right below the seats. Ready stays above the preview when you change decks.',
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
