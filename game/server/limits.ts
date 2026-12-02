import type { Client } from 'pg'
import { digest } from './accounts/credentials.ts'
import { publicOrigin } from './network.ts'
import { check } from './validation.ts'

export type Limits = ReturnType<typeof limits>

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
  let nextSizeCheck = 0
  let full = false
  const limit = Number(process.env.GAME_STORAGE_MIB ?? 4096)
  if (!Number.isSafeInteger(limit) || limit <= 0) throw Error('Invalid GAME_STORAGE_MIB')
  async function write() {
    if (!publicOrigin) return
    if (performance.now() >= nextSizeCheck) {
      const { rows } = await db.query('SELECT pg_database_size(current_database()) AS bytes')
      full = Number(rows[0].bytes) >= limit * 1024 * 1024
      nextSizeCheck = performance.now() + 15000
    }
    check(!full, 'Game storage is full. Contact the operator.')
  }
  async function admit(owners: string[], newMatch: boolean) {
    if (!publicOrigin) return
    for (const owner of [...new Set(owners)].sort()) {
      await db.query("SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':match-quota'), hashtext($1))", [owner])
      // Match replayExpired(): a finished recording stops using a slot at
      // its deadline, even before cleanup. Undated legacy saves still count.
      const { rows } = await db.query(
        `SELECT count(*) AS retained, count(*) FILTER (WHERE winner IS NULL) AS active
         FROM matches CROSS JOIN LATERAL json_to_record(data::json)
           AS recording(winner text, "replayExpired" boolean, "replayExpiresAt" bigint, "guestExpiresAt" bigint)
         WHERE (c=$1 OR r=$1) AND ("guestExpiresAt" IS NULL OR "guestExpiresAt" > $2) AND (winner IS NULL OR
           ("replayExpired" IS NOT TRUE AND ("replayExpiresAt" IS NULL OR "replayExpiresAt" > $2)))`,
        [owner, Date.now()],
      )
      check(Number(rows[0].active) < 16, 'A player has 16 open matches. Finish or concede one first.')
      check(
        !newMatch || Number(rows[0].retained) < 2000,
        'A player has 2,000 unexpired matches. A slot opens when a replay expires.',
      )
    }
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
  function revision(rev: number) {
    check(!publicOrigin || rev < 4000, 'This match has reached its recording limit. You can still concede.')
  }
  async function guestStart(network: string) {
    check(await takeAttempt(db, 'guest-start:' + network, 60, 'guest'),
      'Guest game limit reached on this network. Resume an existing game, sign in, or try again in an hour.')
  }
  return {
    write,
    limitBytes: limit * 1024 * 1024,
    guestStart,
    start: (...owners: string[]) => admit(owners, true),
    reopen: (...owners: string[]) => admit(owners, false),
    table,
    revision,
  }
}
