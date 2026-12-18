import { createHmac, randomUUID, timingSafeEqual } from 'node:crypto'
import type { Client } from 'pg'
import { digest } from './accounts/credentials.ts'
import { pipeline } from './pipeline.ts'
import { sessionPredicate, type SocketIdentity } from './session.ts'

export type Receipt = { hash: string; result: string }
export type AuthorizedWrite = { previous?: Receipt }

// Browsers echo the original hello ID unchanged when reconnecting. Bind
// its issue time to this seat and login on every replica. It grants no
// access: the ordinary session, owner lock and admission checks still run.
function signature(player: SocketIdentity, nonce: string) {
  return createHmac('sha256', player.session ?? player.owner)
    .update('game-start\0' + player.owner + '\0' + nonce).digest('base64url')
}

export function newConnectionId(player: SocketIdentity) {
  const nonce = randomUUID() + '.' + Date.now()
  return nonce + '.' + signature(player, nonce)
}

const legacyId = /^[a-f0-9]{8}-[a-f0-9]{4}-4[a-f0-9]{3}-[89ab][a-f0-9]{3}-[a-f0-9]{12}$/

export function retryConnectionId(id: unknown, player: SocketIdentity, start: boolean) {
  if (typeof id !== 'string') return false
  // Older replicas did not record start guards. Only revision-protected
  // commands can be recovered from their connection IDs without a receipt.
  if (legacyId.test(id)) return !start
  const match = /^([a-f0-9-]{36})\.(\d{13})\.([\w-]{43})$/.exec(id)
  if (!match || !legacyId.test(match[1])) return false
  const age = Date.now() - Number(match[2])
  // Expire well before the database can sweep a committed guard, even
  // across clock skew. Long-lived tabs still replay ordinary receipts.
  if (start && (age < -60_000 || age > 12 * 3600_000)) return false
  const expected = signature(player, match[1] + '.' + match[2])
  return timingSafeEqual(Buffer.from(expected), Buffer.from(match[3]))
}

// Insert under the receipt lock and roll back with the deal. Even if
// volume eviction or guest cleanup removed the reply, never deal twice.
export async function claimStart(db: Client, owner: string, id: string) {
  const result = await db.query('INSERT INTO game_start_guards(request) VALUES ($1) ON CONFLICT DO NOTHING',
    [digest(owner + '\0' + id)])
  return result.rowCount === 1
}

// The caller holds the shared account lock. Only a valid session can
// take the receipt lock. Keep the lookup in the next statement so a retry
// waiting on another pod sees its commit. Discard the result on denial.
export async function authorizeReceipt(db: Client, player: SocketIdentity, id: string): Promise<AuthorizedWrite | undefined> {
  const { sql, values } = sessionPredicate(player)
  const lock = db.query(`SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':receipts:' || $1,0))
    WHERE ${sql}`, values)
  const [locked, receipts] = await pipeline(db, lock, () =>
    db.query<Receipt>('SELECT hash,result FROM receipts WHERE owner=$1 AND id=$2', [player.owner, id]))
  if (locked.rowCount === 1) return { previous: receipts.rows[0] }
}

const receiptLimit = 512

export async function writeReceipt(db: Client, owner: string, id: string, hash: string, result: object) {
  // Reserve one slot for the new row. Only count the excess, so an owner
  // below the cap needs no ordering or delete scan. At capacity the existing
  // receipts_recent index can supply just the oldest row. Bound older backlogs.
  await db.query(`WITH excess AS (
    SELECT 1 FROM receipts WHERE owner=$1 OFFSET ${receiptLimit - 1} LIMIT ${receiptLimit}
  ), pruned AS (
    DELETE FROM receipts WHERE EXISTS (SELECT 1 FROM excess) AND ctid = ANY(ARRAY(
      SELECT ctid FROM receipts WHERE owner=$1 ORDER BY created_at LIMIT (SELECT count(*) FROM excess)
    ))
  ) INSERT INTO receipts(owner,id,hash,result,created_at) VALUES ($1,$2,$3,$4,clock_timestamp())`,
  [owner, id, hash, JSON.stringify(result)])
}

// Run one small batch at a time. Skip locked rows on mutable tables.
export async function sweepTransient(db: Client) {
  await db.query("DELETE FROM lobby_messages WHERE created_at <= now() - interval '24 hours'")
  // Guards are immutable. FOR UPDATE would require granting the game
  // permission to change their expiry. Concurrent deletes are harmless.
  const guards = await db.query(`DELETE FROM game_start_guards WHERE request IN
    (SELECT request FROM game_start_guards WHERE expires <= now() ORDER BY expires LIMIT 512)`)
  let more = guards.rowCount === 512
  for (const table of ['receipts', 'sessions', 'email_verifications', 'account_attempts', 'join_push_devices', 'join_push_deliveries']) {
    const expired = table === 'receipts' ? "created_at <= now() - interval '1 hour'" : 'expires <= now()'
    const { rowCount } = await db.query(`DELETE FROM ${table} WHERE ctid IN
      (SELECT ctid FROM ${table} WHERE ${expired} LIMIT 512 FOR UPDATE SKIP LOCKED)`)
    if (rowCount === 512) more = true
  }
  return more
}
