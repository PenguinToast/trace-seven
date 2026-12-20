import { setTimeout as delay } from 'node:timers/promises'
import pg from 'pg'
import { installMatchSummary, matchSummaryFunctions } from './schema.ts'

// PostgreSQL 14/16 have no transaction timeout. Send the lock-bearing
// statement and COMMIT together so a stalled initializer can't hold the
// lock between round trips. Retry contention only after releasing the locks.
async function step(db: pg.Client, sql: string) {
  for (let attempt = 1; ; attempt++) {
    try {
      const results = await db.query(`BEGIN;
        SET LOCAL lock_timeout = '100ms';
        SET LOCAL statement_timeout = '1s';
        ${sql}
        COMMIT;`)
      // node-postgres returns one result per statement in a simple query.
      if (!Array.isArray(results)) throw Error('Missing match migration results.')
      return results.at(-2) as pg.QueryResult
    } catch (error) {
      await db.query('ROLLBACK')
      if ((error as pg.DatabaseError).code !== '55P03' || attempt >= 8) throw error
      await delay(100)
    }
  }
}

export async function summaryColumn(db: pg.Client) {
  const { rows: [column] } = await db.query(`
    SELECT attgenerated,
      EXISTS (SELECT 1 FROM pg_trigger WHERE tgrelid=attrelid AND tgname='record_match_summary'
              AND tgenabled IN ('O','A')) AS maintained
    FROM pg_attribute WHERE attrelid='matches'::regclass AND attname='summary' AND NOT attisdropped`)
  if (!column) return
  if (column.attgenerated === 's') return 'generated'
  if (!column.maintained) throw Error('Match summary trigger is missing or disabled.')
  return 'trigger'
}

// Called outside a transaction by the schema owner. On a retry the
// column and trigger already exist together, so no DDL lock is needed.
export async function upgradeMatchSummaries(db: pg.Client, role?: string) {
  const column = await summaryColumn(db)
  // Local standalone databases can already compute the summary on write.
  if (column === 'generated') return
  if (!column) {
    // Older replicas must be able to write as soon as the trigger is live.
    const grant = role ? `GRANT EXECUTE ON FUNCTION match_summary_for(text,text,text,text),
                           record_match_summary() TO ${pg.escapeIdentifier(role)};` : ''
    await step(db, matchSummaryFunctions + grant + installMatchSummary)
  }

  // The trigger derives each summary from the current row. A concurrent
  // move also fills it. Lock before counting so a raced update or deletion
  // cannot turn a full batch into a false end-of-backfill signal.
  for (;;) {
    const batch = await step(db, `
      WITH pending AS (
        SELECT id FROM matches WHERE summary IS NOT DISTINCT FROM NULL
        ORDER BY id LIMIT 64 FOR NO KEY UPDATE
      )
      UPDATE matches m SET summary=NULL FROM pending p WHERE m.id=p.id;`)
    if (batch.rowCount === 0) return
  }
}
