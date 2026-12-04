import { readFileSync } from 'node:fs'
import type { Client } from 'pg'
import type { Release, ReleaseInfo, ReleaseNotes } from '../protocol.ts'
import { releaseNumber } from '../version.ts'

// Assign a new ID and replace the highlights when publishing player-facing
// changes. Rebuilding the same edition only adds a build stamp.
const notesId = 'turn-planning-and-mouse-controls'
const notes: ReleaseNotes = {
  title: 'Turn planning and mouse controls',
  changes: [
    'See who paid a toll, broke or bypassed ice, or stopped a run in the match log. Split payments show where the credits came from.',
    'Choose Plan next action to pass and pick your next click in one go. If your opponent acts, you get to choose again.',
    'Use Keep my pass before a turn begins to skip the same decision next time. A new opportunity brings the stop back.',
    'Smart asks less often about repeat installs, False Lead and virus purges.',
    'Search the Field guide for a term, a topic or an example card. Clear the search to return to your place.',
    'Use the arrows in the deck workshop to browse a deck or search results. Add and remove copies while you read.',
    'Compare both Skirmish decks on a small screen. Open Deck details for abilities, strategy and the full list.',
    'See card names in hand. Use the mouse to lift cards and inspect stacked ice during installs, even with a tablet or touchscreen connected.',
    'On short screens, see extra run costs by the server name and jump between Servers and Hand for free.',
    'Return to the puzzle you picked after rotating your phone. Long lines of campaign dialogue have more room, too.',
    'Swipe across servers without starting a run. Hold a card to see where you can drag it.',
    'Between clicks, play a highlighted ability or rez immediately. Choose Respond or press Shift+Q to take priority first.',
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
