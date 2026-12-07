import { deflateSync } from 'node:zlib'
import type { Client } from 'pg'
import { compactFrame } from '../engine/recordedMessages.ts'
import { compactReplayVersion } from '../protocol.ts'
import type { Recording } from './recording.ts'

// Temporary bridge for the first rolling deployment. Mark the same database
// session *before* it takes the shared schema lease, and keep both until exit.
// An older replica takes only the schema lease, even while draining sockets.
const pending = new WeakSet<Client>()
export async function registerRecordingReader(db: Client) {
  await db.query("SELECT pg_advisory_lock_shared(hashtext('netrunner-recording-v3'), hashtext(current_schema()))")
  pending.add(db)
}

export async function hasLegacyReader(db: Client) {
  const { rows } = await db.query(`
    WITH leases AS (
      SELECT pid,classid FROM pg_locks WHERE locktype='advisory' AND granted AND objsubid=2
        AND database=(SELECT oid FROM pg_database WHERE datname=current_database())
        AND objid=hashtext(current_schema())::oid AND pid<>pg_backend_pid()
    )
    SELECT pid FROM leases WHERE classid=hashtext('netrunner')::oid
    EXCEPT SELECT pid FROM leases WHERE classid=hashtext('netrunner-recording-v3')::oid`)
  return rows.length > 0
}

// A pre-v3 binary cannot be rolled back onto a database once v3 writes
// begin. After the last old session exits there is no per-move lock scan.
export async function needsLegacyWriter(db: Client) {
  if (!pending.has(db)) return false
  if (await hasLegacyReader(db)) return true
  pending.delete(db)
  return false
}

export function encodeV2({ frame, menu, digest, build }: Recording) {
  return deflateSync(JSON.stringify({ formatVersion: compactReplayVersion, frame: compactFrame(frame), menu, digest, build }), { level: 6 })
}
