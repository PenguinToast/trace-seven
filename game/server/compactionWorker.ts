import { parentPort } from 'node:worker_threads'
import { compactFinished } from './replayRetention.ts'
import { openCompaction } from './storage.ts'
import { report } from './validation.ts'

// Only match IDs cross the thread boundary. One failed recording cannot
// undo other games or leave a partially rewritten parent chain.
parentPort!.once('message', async (data: string[]) => {
  const db = await openCompaction()
  db.on('error', report)
  try {
    for (const id of data) {
      await db.query('BEGIN')
      try {
        await compactFinished(db, id)
        await db.query('COMMIT')
      } catch (error) {
        await db.query('ROLLBACK')
        report(error)
      }
    }
  } finally {
    await db.end()
  }
  process.exit(0)
})
