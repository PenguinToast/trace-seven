import type { Client } from 'pg'

export type SocketIdentity = { owner: string; user: string | null; session?: string }

// Check the identity captured at hello against the same snapshot as the
// command. Notifications can arrive after a rename, logout or guest claim.
export async function validSession(db: Client, player: SocketIdentity): Promise<boolean> {
  const { owner, user, session } = player
  if (!session) return user === null && !(await db.query('SELECT 1 FROM accounts WHERE owner=$1', [owner])).rowCount
  return !!(await db.query(`SELECT 1 FROM sessions JOIN accounts USING(owner)
    WHERE owner=$1 AND token=$2 AND username=$3 AND expires>now()`, [owner, session, user])).rowCount
}
