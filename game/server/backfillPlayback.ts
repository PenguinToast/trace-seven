import { pathToFileURL } from 'node:url'
import { deflateSync, inflateSync } from 'node:zlib'
import type pg from 'pg'
import { validPlaybackMove } from '../engine/playbackMove.ts'
import { restoreFrame } from '../engine/recordedMessages.ts'
import { compactReplayVersion } from '../protocol.ts'
import type { Side } from '../types.ts'
import { historicalMove } from './historicalMove.ts'
import { decode } from './recording.ts'
import { runRecordingMaintenance, withRecordingLock } from './recordingMaintenance.ts'

type Row = {
  id: string; rev: number; parent: number; side: Side | null; key: string | null
  frame: Buffer; label: string | null; previous: Buffer | null
}
type Change = Row & { updated: Buffer }

// Lock matches in the same order as retention. Verify all read inputs in
// the write statement, including a missing/pruned parent and any old label.
// Both a child and its parent can be upgraded in this statement's snapshot.
async function writeBatch(db: pg.Client, batch: Change[]) {
  const result = await db.query(`
    WITH locked AS MATERIALIZED (
      SELECT id FROM matches WHERE id=ANY($1::text[]) ORDER BY id FOR UPDATE SKIP LOCKED
    )
    UPDATE steps s SET frame=b.updated
    FROM unnest($1::text[], $2::int[], $3::int[], $4::text[], $5::text[],
      $6::bytea[], $7::text[], $8::bytea[], $9::bytea[])
      AS b(id,rev,parent,actor,old_key,original,label,previous,updated)
    JOIN locked USING (id)
    LEFT JOIN decisions d USING (id,rev)
    LEFT JOIN steps p ON p.id=b.id AND p.rev=b.parent
    WHERE s.id=b.id AND s.rev=b.rev AND s.parent=b.parent AND s.frame=b.original
      AND s.side IS NOT DISTINCT FROM b.actor AND s.key IS NOT DISTINCT FROM b.old_key
      AND d.label IS NOT DISTINCT FROM b.label AND p.frame IS NOT DISTINCT FROM b.previous`,
  [batch.map(c => c.id), batch.map(c => c.rev), batch.map(c => c.parent), batch.map(c => c.side),
    batch.map(c => c.key), batch.map(c => c.frame), batch.map(c => c.label), batch.map(c => c.previous),
    batch.map(c => c.updated)])
  return result.rowCount!
}

export async function backfillPlayback(db: pg.Client, { apply = false } = {}) {
  return withRecordingLock(db, apply, async () => {
    const stats = { scanned: 0, needsBackfill: 0, updated: 0, busy: 0, invalid: 0,
      unpromoted: 0, legacy: 0, masked: 0, plannedByteChange: 0 }
    let id = '', rev = -1
    for (;;) {
      // Scan retained rows, including report-pinned forks. Never rebuild a
      // removed payload or infer a parent from a neighboring revision.
      const { rows } = await db.query<Row>(`
        WITH batch AS MATERIALIZED (
          SELECT id,rev,parent,side,key,frame FROM steps
          WHERE (id,rev)>($1,$2) AND octet_length(frame)>0 ORDER BY id,rev LIMIT 64
        )
        SELECT b.*,d.label,p.frame AS previous FROM batch b
        LEFT JOIN decisions d USING (id,rev)
        LEFT JOIN steps p ON p.id=b.id AND p.rev=b.parent
        ORDER BY b.id,b.rev`, [id, rev])
      if (!rows.length) return stats
      const changes: Change[] = []
      for (const row of rows) {
        id = row.id
        rev = row.rev
        stats.scanned++
        try {
          const json = inflateSync(row.frame).toString()
          const value = JSON.parse(json)
          if (value.formatVersion === undefined) {
            stats.unpromoted++
            continue
          }
          if (value.formatVersion !== compactReplayVersion || (rev ? row.parent < 0 || row.parent >= rev : row.parent !== -1))
            throw Error('Unsupported recording')
          restoreFrame(value.frame)
          const playback = value.playback === undefined
            ? historicalMove(row.previous?.length ? decode({ frame: row.previous }) : undefined, row)
            : value.playback
          if (!validPlaybackMove(playback) || (playback.kind === 'opening' ? rev !== 0 : !rev || playback.actor !== row.side))
            throw Error('Invalid recorded move')
          if (playback.kind === 'legacy') stats.legacy++
          if (playback.kind === 'private') stats.masked++
          if (value.playback !== undefined) continue
          // Preserve unknown fields, numeric spellings and recovery material.
          const at = json.lastIndexOf('}')
          const updated = deflateSync(json.slice(0, at) + ',"playback":' + JSON.stringify(playback) + json.slice(at), { level: 6 })
          stats.needsBackfill++
          stats.plannedByteChange += updated.length - row.frame.length
          if (apply) changes.push({ ...row, updated })
        } catch {
          // No raw boards, moves or exception payloads in operator output.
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
  await runRecordingMaintenance('playback', async (db, apply) => {
    const stats = await backfillPlayback(db, { apply })
    if (stats.busy || stats.invalid || stats.unpromoted) process.exitCode = 1
    return stats
  })
}
