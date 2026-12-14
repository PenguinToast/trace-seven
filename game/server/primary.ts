import { setTimeout as delay } from 'node:timers/promises'
import pg from 'pg'

const retryable = new Set([
  'ECONNREFUSED', 'ECONNRESET', 'ETIMEDOUT', 'EPIPE', 'EHOSTUNREACH', 'ENETUNREACH', 'EAI_AGAIN',
  '08001', '08003', '08006', '57P01', '57P02', '57P03',
])

// A FATAL can reject an active query before pg emits the session error.
// Never turn that race into a policy close or a definitive move rejection.
export function lostSession(error: unknown) {
  return error instanceof pg.DatabaseError && (error.severity === 'FATAL' || error.severity === 'PANIC') ||
    error instanceof Error && (error.message === 'Connection terminated unexpectedly' ||
      error.message === 'Client has encountered a connection error and is not queryable')
}

class Standby extends Error {}

function unavailable(error: unknown) {
  if (error instanceof AggregateError) return error.errors.length > 0 && error.errors.every(unavailable)
  if (!(error instanceof Error)) return false
  return error instanceof Standby || retryable.has((error as NodeJS.ErrnoException).code ?? '') ||
    error.message === 'timeout expired' || error.message === 'Query read timeout' ||
    error.message === 'Connection terminated unexpectedly'
}

// Retry only the connection and a read-only probe. Never rerun a migration,
// lock acquisition, transaction or command on another session.
export async function connectPrimary(connectionString = process.env.DATABASE_URL, waitMs = 90_000, pipeline = false) {
  if (!connectionString) throw Error('Set DATABASE_URL to a PostgreSQL connection URL')
  const deadline = performance.now() + waitMs
  let backoff = 250
  for (;;) {
    const remaining = () => Math.max(1, Math.min(3000, Math.ceil(deadline - performance.now())))
    const db = new pg.Client({ connectionString, connectionTimeoutMillis: remaining(), pipeline })
    let failure: Error | undefined
    const failed = (error: Error) => { failure = error }
    db.on('error', failed)
    try {
      await db.connect()
      const probe = {
        text: "SELECT NOT pg_is_in_recovery() AND current_setting('transaction_read_only') = 'off' AS writable",
        query_timeout: remaining(),
      }
      const { rows } = await db.query(probe)
      if (failure) throw failure
      if (rows[0]?.writable !== true) throw new Standby('PostgreSQL is read-only')
      db.off('error', failed)
      return db
    } catch (error) {
      void db.end().catch(() => {})
      if (!unavailable(error)) throw error
      const pause = Math.ceil(backoff * (0.5 + Math.random() / 2))
      if (performance.now() + pause >= deadline) throw Error('Timed out waiting for writable PostgreSQL')
      if (backoff === 250) console.warn('Waiting for writable PostgreSQL before startup.')
      await delay(pause)
      backoff = Math.min(backoff * 2, 3000)
    }
  }
}
