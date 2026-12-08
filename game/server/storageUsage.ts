import type { Client } from 'pg'

// Fixed labels only. PostgreSQL reports allocated relation files, including
// indexes and TOAST, without scanning any private rows.
export const storageTables = [
  'steps', 'decisions', 'matches', 'rooms', 'receipts', 'accounts', 'sessions', 'account_attempts',
  'email_verifications', 'bug_reports', 'release_bundles', 'game_releases', 'game_release_changes',
  'lobby_messages', 'admin_accounts',
] as const

export async function storageUsage(db: Client) {
  const { rows } = await db.query(`SELECT pg_database_size(current_database()) AS bytes,
    (SELECT json_object_agg(name, pg_total_relation_size(to_regclass(name)))
     FROM unnest($1::text[]) AS tables(name)) AS sizes`, [storageTables])
  return { bytes: Number(rows[0].bytes), sizes: rows[0].sizes as Record<string, number | null> }
}
