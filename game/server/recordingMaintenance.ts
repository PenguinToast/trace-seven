import pg from 'pg'
import { registerRecordingReader } from './recordingRollout.ts'

// A compacted frame and its promoted counterpart must never overwrite one
// another. Keep the existing advisory key for compatibility with older tools.
export async function withRecordingLock<T>(db: pg.Client, apply: boolean, work: () => Promise<T>) {
  if (!apply) return work()
  const lock = "hashtext('netrunner-compact-recordings'),hashtext(current_schema())"
  if (!(await db.query('SELECT pg_try_advisory_lock(' + lock + ') AS ok')).rows[0].ok)
    throw Error('Another recording maintenance operation is in progress')
  try {
    return await work()
  } finally {
    await db.query('SELECT pg_advisory_unlock(' + lock + ')')
  }
}

export async function runRecordingMaintenance(name: string, run: (db: pg.Client, apply: boolean) => Promise<object>) {
  const mode = process.argv[2]
  if (process.argv.length !== 3 || (mode !== '--dry-run' && mode !== '--apply'))
    throw Error('Supply --dry-run or --apply')
  const connectionString = process.env.DATABASE_URL
  if (!connectionString) throw Error('Set DATABASE_URL')
  const db = new pg.Client({ connectionString, application_name: 'trace7-recording-' + name,
    statement_timeout: 15000, lock_timeout: 1000, idle_in_transaction_session_timeout: 10000 })
  await db.connect()
  try {
    await db.query('SET search_path = public')
    await registerRecordingReader(db)
    const { rows } = await db.query(`SELECT
      pg_try_advisory_lock_shared(hashtext('netrunner'), hashtext(current_schema())) AS compatible,
      EXISTS(SELECT 1 FROM netrunner_migrations WHERE version=10) AS upgraded`)
    if (!rows[0].compatible || !rows[0].upgraded)
      throw Error('Recording ' + name + ' requires schema migration 10 and a compatible Netrunner deployment')
    const stats = await run(db, mode === '--apply')
    console.log(JSON.stringify({ mode, ...stats }))
  } finally {
    await db.end()
  }
}
