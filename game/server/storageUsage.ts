import pg, { type Client } from 'pg'
import { report } from './validation.ts'

// Fixed labels only. PostgreSQL reports allocated relation files, including
// indexes and TOAST, without scanning any private rows.
export const storageTables = [
  'steps', 'decisions', 'matches', 'rooms', 'receipts', 'accounts', 'sessions', 'account_attempts',
  'email_verifications', 'bug_reports', 'release_bundles', 'game_releases', 'game_release_changes',
  'lobby_messages', 'admin_accounts',
] as const

export async function storageUsage(db: Client) {
  const { rows } = await db.query(`SELECT pg_database_size(current_database()) AS bytes,
    to_regprocedure('trace7_metrics.storage()') IS NOT NULL AS estimates,
    (SELECT json_object_agg(name, pg_total_relation_size(to_regclass(name)))
     FROM unnest($1::text[]) AS tables(name)) AS sizes`, [storageTables])
  return {
    bytes: Number(rows[0].bytes), sizes: rows[0].sizes as Record<string, number | null>,
    estimates: rows[0].estimates as boolean,
  }
}

// The operator's pgstattuple_approx wrapper skips all-visible pages. A busy
// heap can still require substantial I/O, so bound it on a separate session.
export async function liveStorageUsage(connectionString = process.env.DATABASE_URL) {
  const db = new pg.Client({
    connectionString, application_name: 'trace7-storage', connectionTimeoutMillis: 3000,
    statement_timeout: 15000, lock_timeout: 1000,
  })
  db.on('error', report)
  try {
    await db.connect()
    const { rows: [row] } = await db.query('SELECT game, steps, reusable FROM trace7_metrics.storage()')
    return { game: Number(row.game), steps: Number(row.steps), reusable: Number(row.reusable) }
  } finally {
    await db.end()
  }
}
