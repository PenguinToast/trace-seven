import pg from 'pg'
import { definitelyRejectedReport, type BugReportMail } from './accounts/mailTransport.ts'
import { report } from './validation.ts'

type Delivery = (mail: BugReportMail) => Promise<void>

// Claim one committed report before contacting Resend. A crashed pod
// leaves the same report ID available for retry after its lease expires.
export async function deliverNextReport(db: Pick<pg.Client, 'query'>, deliver: Delivery) {
  const { rows: [item] } = await db.query<{
    report_id: string; description: string; reply_to: string | null; attempts: number; previously_uncertain: boolean
  }>(`WITH due AS (
    SELECT report_id, uncertain_since FROM bug_report_mail WHERE next_attempt <= now()
      AND (uncertain_since IS NULL OR uncertain_since > now() - interval '23 hours')
    ORDER BY next_attempt, report_id LIMIT 1 FOR UPDATE SKIP LOCKED
  )
  UPDATE bug_report_mail q SET attempts=q.attempts+1,
    uncertain_since=coalesce(q.uncertain_since,now()),
    next_attempt=now() + interval '1 minute' * (1 << least(q.attempts, 6))
  FROM due JOIN admin_reports r ON r.id=due.report_id
  WHERE q.report_id=due.report_id
  RETURNING q.report_id, r.description, q.reply_to, q.attempts, due.uncertain_since IS NOT NULL AS previously_uncertain`)
  if (!item) return false

  try {
    await deliver({ id: item.report_id, description: item.description, replyTo: item.reply_to ?? undefined })
  } catch (error) {
    // A definitive rejection (including a quota limit) can safely wait
    // across days, unless an earlier attempt might already have delivered.
    // Keep ambiguous sends inside Resend's 24-hour idempotency window.
    if (!item.previously_uncertain && definitelyRejectedReport(error)) {
      await db.query('UPDATE bug_report_mail SET uncertain_since=NULL WHERE report_id=$1 AND attempts=$2',
        [item.report_id, item.attempts])
    }
    console.warn('Bug report mail pending for retry', item.report_id)
    return true
  }
  // If this lease expired while the process was suspended, allow the
  // newer claimant to acknowledge its own attempt. Resend deduplicates
  // both attempts using the report ID.
  await db.query('DELETE FROM bug_report_mail WHERE report_id=$1 AND attempts=$2', [item.report_id, item.attempts])
  return true
}

export function startReportMail(deliver: Delivery) {
  // The external request and queue queries must never occupy the gameplay
  // connection or keep a report submission's transaction open.
  const pollMs = 30_000
  const pool = new pg.Pool({
    connectionString: process.env.DATABASE_URL, max: 1, application_name: 'trace7-report-mail',
    // Keep the one connection across quiet polls, including timer drift.
    idleTimeoutMillis: 3 * pollMs,
    connectionTimeoutMillis: 5_000, statement_timeout: 15_000, lock_timeout: 5_000,
  })
  pool.on('error', report)
  let running: Promise<void> | undefined
  let stopping = false
  async function drain() {
    while (!stopping && await deliverNextReport(pool, deliver)) { /* Claim the next due report. */ }
  }
  function wake() {
    if (!stopping && !running) running = drain().catch(report).finally(() => { running = undefined })
  }
  const timer = setInterval(wake, pollMs).unref()
  wake()
  return {
    wake,
    async close() {
      stopping = true
      clearInterval(timer)
      await running
      await pool.end()
    },
  }
}
