import type { Client } from 'pg'

// The caller authenticates the session first. Read membership in the same
// transaction as the privileged operation, including live board deliveries.
export async function isAdmin(db: Client, owner: string): Promise<boolean> {
  const result = await db.query('SELECT 1 FROM admin_accounts WHERE owner=$1', [owner])
  return result.rowCount === 1
}
