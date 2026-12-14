import type { Client } from 'pg'
import type { MatchRow } from './saveMatch.ts'

export type SocketIdentity = { owner: string; user: string | null; session?: string }

// Check the identity captured at hello against the same snapshot as the
// command. Notifications can arrive after a rename, logout or guest claim.
export async function validSession(db: Client, player: SocketIdentity): Promise<boolean> {
  const { owner, user, session } = player
  if (!session) return user === null && !(await db.query('SELECT 1 FROM accounts WHERE owner=$1', [owner])).rowCount
  return !!(await db.query(`SELECT 1 FROM sessions JOIN accounts USING(owner)
    WHERE owner=$1 AND token=$2 AND username=$3 AND expires>now()`, [owner, session, user])).rowCount
}

// An unchanged position and its readers must be visible at the same snapshot.
// A missing row means the caller must reload the match and select readers again.
export async function authorizedReaders(db: Client, players: SocketIdentity[], row?: MatchRow) {
  const values: unknown[] = [players.map(p => p.owner), players.map(p => p.session ?? null)]
  if (row) values.push(row.id, row.xmin, row.ctid)
  const { rows } = await db.query<{ readers: number[] }>(`
    SELECT ARRAY(
      SELECT (p.ordinality - 1)::integer
      FROM unnest($1::text[], $2::text[]) WITH ORDINALITY AS p(owner,token,ordinality)
      WHERE (p.token IS NULL AND NOT EXISTS (SELECT 1 FROM accounts a WHERE a.owner=p.owner))
         OR EXISTS (SELECT 1 FROM sessions s WHERE s.owner=p.owner AND s.token=p.token AND s.expires>now())
    ) AS readers
    ${row ? 'FROM matches WHERE id=$3 AND xmin=$4::xid AND ctid=$5::tid' : ''}`, values)
  return rows[0]?.readers
}
