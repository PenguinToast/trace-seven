import pg from 'pg'
import type { GameplayTelemetry } from './gameplayTelemetry.ts'
import { annotateCommand, annotateStep, tracingActive, type CommitSample } from './tracing.ts'

const slowMs = 100

// Never queue the probe on a connection that serves players. Only inspect
// our writer's COMMIT, and leave even the statement text in PostgreSQL.
async function sampleCommit(pid: number, connectionString: string): Promise<CommitSample> {
  const probe = new pg.Client({
    connectionString, connectionTimeoutMillis: 300, statement_timeout: 150, query_timeout: 250,
    application_name: 'trace7-commit-probe',
  })
  probe.on('error', () => {}) // An idle observer disconnect must not restart the game.
  try {
    await probe.connect()
    const { rows: [row] } = await probe.query(`
      SELECT state, wait_event_type, wait_event,
        extract(epoch FROM (CASE WHEN state='active' THEN clock_timestamp() ELSE state_change END
          - query_start)) * 1000000 AS server_us
      FROM pg_catalog.pg_stat_activity
      WHERE pid=$1 AND usename=current_user AND datname=current_database()
        AND query='COMMIT' AND state IN ('active','idle')`, [pid])
    if (!row) return { commit_probe: 'other' }
    const active = row.state === 'active'
    const sample: CommitSample = { commit_probe: active ? 'active' : 'finished', server_us: Math.max(0, Math.round(row.server_us)) }
    // Extension wait names are user-defined. Keep only built-in categories.
    if (active && /^(Activity|BufferPin|Client|IO|IPC|Lock|LWLock|Timeout)$/.test(row.wait_event_type)) {
      sample.wait_event_type = row.wait_event_type
      if (typeof row.wait_event === 'string' && /^[A-Za-z][A-Za-z0-9_]{0,62}$/.test(row.wait_event))
        sample.wait_event = row.wait_event
    }
    return sample
  } finally {
    await probe.end()
  }
}

export function gameCommit(db: pg.Client, gameplay?: GameplayTelemetry) {
  // node-postgres receives the backend PID during the initial handshake.
  const pid = 'processID' in db ? db.processID : undefined
  const connectionString = process.env.DATABASE_URL
  let probing = false
  return async () => {
    const trace = tracingActive()
    if (!trace && !gameplay) {
      await db.query('COMMIT')
      return
    }
    const start = performance.now()
    const sample: CommitSample = { commit_probe: 'late' }
    // At most one independent sample in flight per writer. Only use results
    // already available when COMMIT settles. Never delay or retry a write.
    const timer = trace && setTimeout(async () => {
      const at = performance.now()
      sample.probe_lag_us = Math.max(0, Math.round((at - start - slowMs) * 1000))
      if (probing) { sample.commit_probe = 'busy'; return }
      if (!connectionString || typeof pid !== 'number') { sample.commit_probe = 'unavailable'; return }
      probing = true
      sample.commit_probe = 'pending'
      try {
        Object.assign(sample, await sampleCommit(pid, connectionString))
      } catch {
        sample.commit_probe = 'unavailable'
      } finally {
        probing = false
        sample.probe_elapsed_us = Math.round((performance.now() - at) * 1000)
      }
    }, slowMs).unref()
    try {
      await db.query('COMMIT')
    } finally {
      const ms = performance.now() - start
      if (timer) clearTimeout(timer)
      if (trace && ms >= slowMs) {
        annotateCommand({ slow_commit: 1 })
        annotateStep(sample)
      }
      // No telemetry failure can change an acknowledged write or mask a lost acknowledgement.
      try { gameplay?.commit(ms) } catch { console.warn('Unable to record commit duration.') }
    }
  }
}
