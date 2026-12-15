import type { Client } from 'pg'
import { matchErrors } from '../protocol.ts'
import { digest } from './accounts/credentials.ts'
import { publicOrigin } from './network.ts'
import { check } from './validation.ts'

export type Limits = ReturnType<typeof limits>
export const canRecord = (rev: number) => !publicOrigin || rev < 4000
export function checkRevision(rev: number) {
  check(canRecord(rev), 'This match has reached its recording limit. You can still concede.')
}

// Keep the lock and bucket digest compatible with older pods. A guest burst
// and a full account pool must never consume each other's allocation.
export async function takeAttempt(db: Client, key: string, max: number, pool: 'account' | 'guest' = 'account') {
  const [minutes, capacity] = pool === 'guest' ? [60, 5000] : [10, 10000]
  await db.query("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':account-attempts',0))")
  await db.query('DELETE FROM account_attempts WHERE expires<=now()')
  const result = await db.query(`INSERT INTO account_attempts(bucket,expires,attempts,pool)
    SELECT $1, now()+$3::int * interval '1 minute', 1, $5
    WHERE EXISTS(SELECT 1 FROM account_attempts WHERE bucket=$1)
      OR NOT EXISTS(SELECT 1 FROM account_attempts WHERE pool=$5 OFFSET $4 LIMIT 1)
    ON CONFLICT (bucket) DO UPDATE SET attempts=account_attempts.attempts+1, pool=excluded.pool
    WHERE account_attempts.attempts < $2 RETURNING 1`, [digest(key), max, minutes, capacity - 1, pool])
  return !!result.rowCount
}

// Match and table admission run in the same transaction as the new seat
// or game. Only admissions sharing a quota need to wait for each other.
export function limits(db: Client) {
  async function admit(owners: string[], newMatch: boolean) {
    if (!publicOrigin) return
    // Lock in stable order, then check the caller first even when both are full.
    const seats = [...new Set(owners)]
    for (const owner of [...seats].sort())
      await db.query("SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':match-quota'), hashtext($1))", [owner])
    let full: string | undefined
    for (const owner of seats) {
      // A deadline frees both slots immediately, even before the daily sweep.
      const { rows } = await db.query(
        `SELECT count(*) AS retained, count(*) FILTER (WHERE winner IS NULL) AS active
         FROM matches CROSS JOIN LATERAL json_to_record(data::json)
           AS recording(winner text, "replayExpired" boolean, "replayExpiresAt" bigint, "guestExpiresAt" bigint, "openExpiresAt" bigint)
         WHERE (c=$1 OR r=$1) AND ("guestExpiresAt" IS NULL OR "guestExpiresAt" > $2)
           AND CASE WHEN winner IS NULL THEN "openExpiresAt" IS NULL OR "openExpiresAt" > $2
                    ELSE "replayExpired" IS NOT TRUE AND ("replayExpiresAt" IS NULL OR "replayExpiresAt" > $2) END`,
        [owner, Date.now()],
      )
      // Conceding frees an open slot but retains a recording. Only offer
      // the picker when neither seat is blocked by the recording limit.
      check(
        !newMatch || Number(rows[0].retained) < 2000,
        'A player has 2,000 unexpired matches. A slot opens when a replay expires.',
      )
      if (Number(rows[0].active) >= 16) full ??= owner
    }
    check(full === undefined, full === owners[0] ? matchErrors.full : matchErrors.opponentFull, 'open_limit')
  }
  async function table(owners: string[], joining = false) {
    if (!publicOrigin) return
    await db.query("SELECT pg_advisory_xact_lock(hashtext('netrunner-room-quota'), hashtext(current_schema()))")
    const { rows } = await db.query(
      `SELECT data::json#>>'{seats,corp,owner}' AS c, data::json#>>'{seats,runner,owner}' AS r
       FROM rooms WHERE data::json->>'match' IS NULL`,
    )
    check(joining || rows.length < 128, 'All tables are in use. Try again later.')
    for (const owner of owners)
      check(
        rows.filter((r) => r.c === owner || r.r === owner).length < 4,
        'Leave an open table before taking another seat.',
      )
  }
  async function guestStart(network: string) {
    check(await takeAttempt(db, 'guest-start:' + network, 60, 'guest'),
      'Guest game limit reached on this network. Resume an existing game, sign in, or try again in an hour.')
  }
  return {
    guestStart,
    start: (...owners: string[]) => admit(owners, true),
    reopen: (...owners: string[]) => admit(owners, false),
    table,
    revision: checkRevision,
  }
}
