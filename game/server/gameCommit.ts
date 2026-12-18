import pg from 'pg'
import type { GameplayTelemetry } from './gameplayTelemetry.ts'
import { annotateCommand, annotateStep, tracingActive, type CommitSample } from './tracing.ts'

const slowMs = 100

// Warm the plan before a stall. Opening a backend and planning the
// pg_stat_activity view can itself require reads from the stalled volume.
// Inspect just this writer. No statement text or backend ID leaves the DB.
async function sampleCommit(probe: pg.Pool, pid: number): Promise<CommitSample> {
  const { rows: [row] } = await probe.query({
    name: 'trace7-writer-wait',
    text: `
      SELECT state, wait_event_type, wait_event,
        extract(epoch FROM (CASE WHEN state='active' THEN clock_timestamp() ELSE state_change END
          - query_start)) * 1000000 AS server_us
      FROM pg_catalog.pg_stat_get_activity($1::int)
      WHERE pid=$1 AND usesysid=current_user::regrole
        AND query='COMMIT' AND state IN ('active','idle')`,
    values: [pid],
  })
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
}

export function gameCommit(db: pg.Client, gameplay?: GameplayTelemetry) {
  // node-postgres receives the backend PID during the initial handshake.
  const pid = 'processID' in db ? db.processID : undefined
  const connectionString = process.env.DATABASE_URL
  let probing = false
  let probe: pg.Pool | undefined
  if (connectionString && typeof pid === 'number' && process.env.OTEL_EXPORTER_OTLP_TRACES_ENDPOINT) {
    probe = new pg.Pool({
      connectionString, application_name: 'trace7-commit-probe', max: 1, idleTimeoutMillis: 0,
      connectionTimeoutMillis: 300, statement_timeout: 150, query_timeout: 250,
      options: '-c plan_cache_mode=force_generic_plan -c default_transaction_read_only=on',
    })
    // Startup can outlast the short connection deadline. Restore a lost
    // observer before the next stall without polling a healthy database.
    probe.on('error', () => {})
    const warm = () => {
      if (probe && !probe.totalCount && !probing) void sampleCommit(probe, pid).catch(() => {})
    }
    const retry = setInterval(warm, 5000).unref()
    db.once('end', () => {
      clearInterval(retry)
      void probe?.end().catch(() => {})
    })
    warm()
  }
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
      if (!probe || typeof pid !== 'number') { sample.commit_probe = 'unavailable'; return }
      probing = true
      sample.commit_probe = 'pending'
      try {
        Object.assign(sample, await sampleCommit(probe, pid))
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
