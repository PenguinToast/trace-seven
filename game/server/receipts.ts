import type { Client } from 'pg'
import { pipeline } from './pipeline.ts'

// A reconnect may land on another pod before the original transaction
// commits. Serialize per owner so simultaneous tabs also share one bound.
export async function readReceipt(db: Client, owner: string, id: string) {
  const locked = db.query("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':receipts:' || $1,0))", [owner])
  const { rows } = await pipeline(db, locked, () =>
    db.query('SELECT hash,result FROM receipts WHERE owner=$1 AND id=$2', [owner, id]))
  return rows[0]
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

// Run one small batch at a time.
// A second pod can assist without waiting on a selected row.
export async function sweepTransient(db: Client) {
  await db.query("DELETE FROM lobby_messages WHERE created_at <= now() - interval '24 hours'")
  let more = false
  for (const table of ['receipts', 'sessions', 'email_verifications', 'account_attempts']) {
    const expired = table === 'receipts' ? "created_at <= now() - interval '1 hour'" : 'expires <= now()'
    const { rowCount } = await db.query(`DELETE FROM ${table} WHERE ctid IN
      (SELECT ctid FROM ${table} WHERE ${expired} LIMIT 512 FOR UPDATE SKIP LOCKED)`)
    if (rowCount === 512) more = true
  }
  return more
}
