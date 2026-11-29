import { readFileSync } from 'node:fs'
import type { Client } from 'pg'
import type { Release, ReleaseInfo, ReleaseNotes } from '../protocol.ts'
import { releaseNumber } from '../version.ts'

// Replace these highlights for each rollout. Earlier builds have their own
// snapshots in game_releases, so this list only covers the upcoming build.
const notes: ReleaseNotes = {
  title: 'A shorter changelog',
  changes: [
    'What’s new shows only the changes for the build you’re playing. Expand Earlier builds to see previous updates.',
  ],
}

export async function recordRelease(db: Client, release: Release): Promise<Release[]> {
  const { number, commit, notes } = release
  // Concurrent pods and retries of one workflow must keep the first timestamp.
  await db.query(`
    INSERT INTO game_releases(number, commit_sha, notes) VALUES ($1, $2, $3)
    ON CONFLICT (number) DO NOTHING`, [number, commit, notes])
  // Fetch one extra snapshot to compare even the oldest visible build with
  // its predecessor. Workflow numbers can skip builds that never went live.
  const visible = 8
  const { rows } = await db.query<{
    number: string; commit_sha: string; notes: ReleaseNotes; first_live: Date
  }>(`SELECT number, commit_sha, notes, first_live FROM game_releases
      WHERE number <= $1 ORDER BY number DESC LIMIT $2`, [number, visible + 1])
  if (rows[0]?.commit_sha !== commit) throw Error('Build number reused for a different commit')
  return rows.slice(0, visible).map((row, index) => {
    // Older snapshots accumulated bullets. Compare original lists before
    // sending them to players, preserving the ledger and the author's order.
    const previous = new Set(rows[index + 1]?.notes.changes)
    const changes = [...new Set(row.notes.changes)].filter(change => !previous.has(change))
    return {
      number: Number(row.number), commit: row.commit_sha, firstLive: row.first_live.getTime(),
      notes: { title: changes.length ? row.notes.title : '', changes },
    }
  })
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
