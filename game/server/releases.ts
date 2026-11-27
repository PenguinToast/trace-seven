import { readFileSync } from 'node:fs'
import type { Client } from 'pg'
import type { Release, ReleaseInfo, ReleaseNotes } from '../protocol.ts'
import { releaseNumber } from '../version.ts'

// Edit these player-facing highlights before publishing a change. The serving
// replica snapshots them so future edits can't rewrite a previous release.
const notes: ReleaseNotes = {
  title: 'Learn on the board and read cards on smaller screens',
  changes: [
    'Learn by playing from your first hand. Practice clearing tags in the new Cover your tracks lesson.',
    'Press and hold a card to enlarge it on a touchscreen. Tap anywhere to close without playing it.',
    'Both identities stay visible. Hover over or tap a badge to learn about tags, memory or bad publicity.',
    'On small screens, Menu puts navigation, settings and match controls together, leaving more room for the board.',
    'Recent changes shows inspection tips until the first play. The Resume icon looks the same across devices.',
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
