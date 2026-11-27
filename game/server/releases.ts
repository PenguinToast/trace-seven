import { readFileSync } from 'node:fs'
import type { Client } from 'pg'
import type { Release, ReleaseInfo, ReleaseNotes } from '../protocol.ts'
import { releaseNumber } from '../version.ts'

// Edit these player-facing highlights before publishing a change. The serving
// replica snapshots them so future edits can't rewrite a previous release.
const notes: ReleaseNotes = {
  title: 'Follow a run from its source',
  changes: [
    'A trail connects the Runner or the card that started a run to the position marker on the attacked server. You can act immediately.',
    'Newly drawn cards settle into the hand with the rightmost card on top, so its title and cost stay visible.',
    'Each player panel keeps the latest source and outcome after the highlight fades. Tap either row to see recent changes from both sides.',
    'Learn to play now switches sides across seven lessons. Steal an agenda, then defend it. Finish with a starter game on each side.',
    'In Catch a tagged Runner, use Ping to set up a flatline. Then run early and remove your tags in Cover your tracks.',
    'Hover over a player’s numbers to see what they mean. On touchscreens, tap credits or clicks for help. Hold a pile or score for help, or tap to open it.',
    'Card, run, navigation and replay controls now use the same icons across devices.',
  ],
}

export async function recordRelease(db: Client, release: Release): Promise<Release[]> {
  const { number, commit, notes } = release
  // Concurrent pods and retries of one workflow must keep the first timestamp.
  await db.query(`
    INSERT INTO game_releases(number, commit_sha, notes) VALUES ($1, $2, $3)
    ON CONFLICT (number) DO NOTHING`, [number, commit, notes])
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
  const [live, ...earlier] = db && releaseNumber ? await recordRelease(db, current) : [current]
  return { live, earlier, started, browser }
}
