import { pathToFileURL } from 'node:url'
import pg from 'pg'
import { guestExpired } from '../protocol.ts'
import { matchHistory } from './history.ts'
import type { Match } from './model.ts'
import { restoreGame } from './recording.ts'

// Use a dedicated connection. A short snapshot keeps the head and its
// ancestors consistent even if a player rewinds during the check.
export async function checkSaves(db: pg.Client) {
  const { timeline, frames } = matchHistory(db)
  const counts = { unchanged: 0, refreshed: 0, blocked: 0 }
  let after = ''
  for (;;) {
    await db.query('BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY')
    try {
      const { rows } = await db.query<{ id: string; data: string }>(
        'SELECT id, data FROM matches WHERE id>$1 ORDER BY id LIMIT 16', [after],
      )
      if (!rows.length) return counts
      for (const { id, data } of rows) {
        after = id
        try {
          const m: Match = JSON.parse(data)
          if (m.winner || m.heistAbandoned || m.replayExpired || guestExpired(m)) continue
          if (m.id !== id) throw Error('Invalid save')
          const game = await restoreGame(m, await timeline(m), revs => frames(m, revs), { verifyAll: true })
          if (game.reissuedMenu) counts.refreshed++
          else counts.unchanged++
        } catch (error) {
          if (error instanceof pg.DatabaseError) throw error
          counts.blocked++
        }
      }
    } finally {
      await db.query('ROLLBACK')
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
