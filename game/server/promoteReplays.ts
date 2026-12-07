import { pathToFileURL } from 'node:url'
import { deflateSync, inflateSync } from 'node:zlib'
import type pg from 'pg'
import { legacyMessage, validMessage } from '../engine/legacyMessages.ts'
import { promoteFrame } from '../engine/promoteReplay.ts'
import type { Move } from './recording.ts'
import { runRecordingMaintenance, withRecordingLock } from './recordingMaintenance.ts'

type Row = { id: string; rev: number; frame: Buffer; key: string | null; label: string | null }
type Change = Row & { updated: Buffer; nextKey: string | null }

// Older recovery inputs can still be watched. Only extend a supported
// semantic move. Keep the original JSON bytes of its private payload.
function readMove(key: string): Move | undefined {
  let move: Move
  try { move = JSON.parse(key) } catch { return }
  const input = move?.input
  if (typeof move?.key !== 'string' || !input || !Array.isArray(input.route)) return
  if ('choice' in input ? typeof input.choice === 'string' : typeof input.control === 'string') return move
}

// Use the same lock order as rewind and retention. A frame cleared after
// planning must stay cleared, even if the match lock is available again.
async function writeBatch(db: pg.Client, changes: Change[]) {
  const result = await db.query(`
    WITH locked AS MATERIALIZED (
      SELECT id FROM matches WHERE id = ANY($1::text[]) ORDER BY id FOR UPDATE SKIP LOCKED
    )
    UPDATE steps s SET frame=b.updated,key=b.next_key
    FROM unnest($1::text[], $2::int[], $3::bytea[], $4::bytea[], $5::text[], $6::text[], $7::text[])
      AS b(id,rev,original,updated,old_key,next_key,label)
    JOIN locked USING (id)
    LEFT JOIN decisions d USING (id,rev)
    WHERE s.id=b.id AND s.rev=b.rev AND s.frame=b.original
      AND s.key IS NOT DISTINCT FROM b.old_key AND d.label IS NOT DISTINCT FROM b.label`,
  [changes.map(c => c.id), changes.map(c => c.rev), changes.map(c => c.frame), changes.map(c => c.updated),
    changes.map(c => c.key), changes.map(c => c.nextKey), changes.map(c => c.label)])
  return result.rowCount!
}

export async function promoteReplays(db: pg.Client, { apply }: { apply: boolean }) {
  return withRecordingLock(db, apply, async () => {
    const stats = { scanned: 0, needsPromotion: 0, updated: 0, busy: 0, invalid: 0,
      decisionMessages: 0, retiredMoves: 0, unknownMessages: 0, plannedByteChange: 0 }
    const serialize = (value: unknown) => JSON.stringify(value, (_, item) => {
      if (item?.key === '@legacy') stats.unknownMessages++
      return item
    })
    let id = '', rev = -1
    for (;;) {
      const { rows } = await db.query<Row>(`
        SELECT id,rev,frame,key,label FROM steps LEFT JOIN decisions USING (id,rev)
        WHERE (id,rev)>($1,$2) AND octet_length(frame)>0
        ORDER BY id,rev LIMIT 64`, [id, rev])
      if (!rows.length) return stats
      const changes: Change[] = []
      for (const row of rows) {
        id = row.id
        rev = row.rev
        stats.scanned++
        try {
          // Keep the entire recording envelope, including older recovery
          // fields and writer stamp. Only add missing display metadata.
          const value = JSON.parse(inflateSync(row.frame).toString())
          const changed = promoteFrame(value.frame, true)
          const json = serialize(value)
          let nextKey = row.key
          if (row.key && row.label) {
            const move = readMove(row.key)
            if (!move) stats.retiredMoves++
            else if (move.labelMessage !== undefined) {
              if (!validMessage(move.labelMessage, row.label)) throw Error('Inconsistent recorded decision')
              serialize(move.labelMessage)
            } else {
              const at = row.key.lastIndexOf('}')
              nextKey = row.key.slice(0, at) + ',"labelMessage":' + serialize(legacyMessage(row.label)) + row.key.slice(at)
              stats.decisionMessages++
            }
          }
          if (!changed && nextKey === row.key) continue
          // Dry run exercises the same conversion, validation and compression
          // as apply. The estimate covers stored payloads before PostgreSQL overhead.
          const updated = changed ? deflateSync(json, { level: 6 }) : row.frame
          if (changed && inflateSync(updated).toString() !== json) throw Error('Recording compression failed')
          stats.needsPromotion++
          stats.plannedByteChange += updated.length - row.frame.length +
            Buffer.byteLength(nextKey ?? '') - Buffer.byteLength(row.key ?? '')
          if (apply) changes.push({ ...row, updated, nextKey })
        } catch {
          // Don't print private board data or permit one bad archive to
          // prevent independent recordings from being migrated.
          stats.invalid++
        }
      }
      if (!changes.length) continue
      const written = await writeBatch(db, changes)
      stats.updated += written
      stats.busy += changes.length - written
    }
  })
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  await runRecordingMaintenance('promotion', async (db, apply) => {
    const stats = await promoteReplays(db, { apply })
    if (stats.busy || stats.invalid) process.exitCode = 1
    return stats
  })
}
