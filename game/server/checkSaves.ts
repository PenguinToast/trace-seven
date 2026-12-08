import { pathToFileURL } from 'node:url'
import pg from 'pg'
import { releaseNumber, version } from '../version.ts'
import { expandArchive, isStored, readStored, unpack, verifyPosition, type ArchiveBase } from './boardStorage.ts'
import { matchHistory } from './history.ts'
import { playableHistory, type Match } from './model.ts'
import { legacyPlaybackOnly } from './legacy/recording.ts'
import { restoreGame, restoreOffer, type Step } from './recording.ts'
import { check } from './validation.ts'

// The terminal result is a recording. Verify every decision the player can
// return to, using the same decision projection and version gate as play.
export async function checkLine(m: Match, line: Step[]) {
  const scope = playableHistory(m)
  if (!scope) return
  check(line[0]?.rev === 0 && line.at(-1)?.rev === m.head)
  check(m.version === version || (m.rulesRelease ?? 0) <= releaseNumber)
  const path = scope.live ? line : line.slice(0, -1)
  if (!path.length) return
  if (isStored(path[0].frame)) {
    let base: ArchiveBase | undefined
    let result: 'unchanged' | 'refreshed' | undefined
    for (const step of path) {
      check(step.parent === (base?.rev ?? -1))
      const saved = readStored(step.frame)
      base = expandArchive(saved, step.rev, base)
      if (!scope.includes(step.rev)) continue
      if (!scope.live && base.state.playbackOnly) {
        verifyPosition(base, saved)
        continue
      }
      const game = restoreOffer(base, m, saved)
      if (game.reissuedMenu) result = 'refreshed'
      else result ??= 'unchanged'
    }
    return result
  }
  // Trim only a recording-only suffix. Every parent of a playable v2
  // position must be verified. Decode those rows once in restoreGame.
  while (!scope.live && path.length && legacyPlaybackOnly(unpack(path.at(-1)!))) path.pop()
  const rows = new Map<number, Step>()
  let head: number | undefined
  for (const step of path) {
    check(step.parent === (head ?? -1))
    rows.set(step.rev, step)
    head = step.rev
  }
  if (head === undefined) return
  const game = await restoreGame({ ...m, head }, path, async () => rows, { verifyAll: true })
  return game.reissuedMenu ? 'refreshed' : 'unchanged'
}

// Keep a consistent view of one branch. Release the snapshot before
// reconstructing an arbitrarily long game, even when a table is busy.
async function snapshot(db: pg.Client, id: string) {
  const { timeline, frames } = matchHistory(db)
  await db.query('BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY')
  try {
    const { rows: [row] } = await db.query('SELECT data FROM matches WHERE id=$1', [id])
    if (!row) return
    const m: Match = JSON.parse(row.data)
    if (!playableHistory(m)) return
    check(m.id === id)
    const path = await timeline(m)
    const data = await frames(m, path.map(d => d.rev))
    return { m, line: path.map(d => ({ ...d, frame: data.get(d.rev)!.frame })) }
  } finally {
    await db.query('ROLLBACK')
  }
}

export async function checkSaves(db: pg.Client) {
  const counts = { unchanged: 0, refreshed: 0, blocked: 0 }
  let after = ''
  for (;;) {
    const { rows } = await db.query<{ id: string }>(
      'SELECT id FROM matches WHERE id>$1 ORDER BY id LIMIT 64', [after],
    )
    if (!rows.length) return counts
    for (const { id } of rows) {
      after = id
      try {
        const data = await snapshot(db, id)
        if (!data) continue
        const result = await checkLine(data.m, data.line)
        if (result) counts[result]++
      } catch (error) {
        if (error instanceof pg.DatabaseError) throw error
        counts.blocked++
      }
    }
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const connectionString = process.env.DATABASE_URL
    if (!connectionString) throw Error('Set DATABASE_URL')
    const db = new pg.Client({ connectionString, application_name: 'trace7-check-saves' })
    // A dropped connection can also emit an error between queries.
    db.on('error', () => { process.exitCode = 2 })
    await db.connect()
    try {
      const counts = await checkSaves(db)
      console.log(JSON.stringify(counts))
      if (counts.blocked && !process.exitCode) process.exitCode = 1
    } finally {
      await db.end()
    }
  } catch {
    // Database and parser errors can quote credentials or private save data.
    console.error('Could not check saves. Check DATABASE_URL and database access.')
    process.exitCode = 2
  }
}
