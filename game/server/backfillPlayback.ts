import { isDeepStrictEqual } from 'node:util'
import { pathToFileURL } from 'node:url'
import type pg from 'pg'
import { compactFrame, restoreFrame } from '../engine/recordedMessages.ts'
import { validPlaybackMove } from '../engine/playbackMove.ts'
import type { Side } from '../types.ts'
import {
  archiveStep, decodeUnpacked, expandArchive,
  isStored, offerFingerprint, readStored, unpack, type ArchiveBase,
} from './boardStorage.ts'
import { hasLegacyReader } from './recordingRollout.ts'
import { historicalMove } from './historicalMove.ts'
import { promoteDecision } from './promoteReplays.ts'
import type { Recording } from './recording.ts'
import { runRecordingMaintenance, withRecordingLock } from './recordingMaintenance.ts'

type Row = {
  rev: number; parent: number; side: Side | null; key: string | null; frame: Buffer
  label: string | null; version: string; decision: string | null
}
type Change = Pick<Row, 'rev' | 'frame' | 'key'> & { clearLabel: boolean }
type Match = { id: string; version: string; head: number }
const totals = () => ({ scanned: 0, needsBackfill: 0, updated: 0, busy: 0, invalid: 0,
  legacy: 0, masked: 0, plannedByteChange: 0 })

// Release the read snapshot before doing any CPU-intensive work. A single
// match is the unit of conversion, including all retained report branches.
async function snapshot(db: pg.Client, id: string) {
  await db.query('BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY')
  try {
    const { rows: [match] } = await db.query<Match>(`
      SELECT id,xmin::text AS version,(data::json->>'head')::int AS head FROM matches WHERE id=$1`, [id])
    const { rows } = await db.query<Row>(`
      SELECT s.rev,s.parent,s.side,s.key,s.frame,d.label,s.xmin::text AS version,d.xmin::text AS decision
      FROM steps s LEFT JOIN decisions d USING (id,rev)
      WHERE s.id=$1 AND octet_length(s.frame)>0 ORDER BY s.rev`, [id])
    await db.query('COMMIT')
    if (match && rows.length) return { match, rows }
  } catch (error) {
    await db.query('ROLLBACK')
    throw error
  }
}

function sameJSON(a: unknown, b: unknown) {
  return isDeepStrictEqual(JSON.parse(JSON.stringify(a)), JSON.parse(JSON.stringify(b)))
}

async function plan(match: Match, rows: Row[], stats: ReturnType<typeof totals>) {
  const original = new Map(rows.map(row => [row.rev, row]))
  if (!original.has(match.head)) throw Error('Missing recording head')
  const changes = new Map<number, Change>()
  // Keep the original offer for the next move, even after its corresponding
  // board has been archived. Forks may still need the older, untouched bytes.
  let lastOffer: { rev: number; record: Recording } | undefined
  function offer(rev: number) {
    if (lastOffer?.rev === rev) return lastOffer.record
    const row = original.get(rev)
    if (row && !isStored(row.frame)) return decodeUnpacked(unpack(row), true)
  }

  // Only the preceding archive is kept expanded. When a fork jumps back to
  // an earlier parent, follow the converted bytes to its nearest checkpoint.
  let last: ArchiveBase | undefined
  function previous(rev: number): ArchiveBase | undefined {
    const path = []
    let base: ArchiveBase | undefined
    while (rev !== -1) {
      if (last?.rev === rev) {
        base = last
        break
      }
      const row = original.get(rev)
      if (!row) throw Error('Missing archive base')
      const saved = readStored(changes.get(rev)?.frame ?? row.frame)
      path.push({ rev, saved })
      if (saved.base === undefined) break
      if (saved.base !== row.parent || row.parent >= rev) throw Error('Invalid archive base')
      rev = row.parent
    }
    for (const step of path.reverse()) base = expandArchive(step.saved, step.rev, base)
    return base
  }

  for (const row of rows) {
    const { rev, parent } = row
    if (rev < 0 || (rev ? parent < 0 || parent >= rev || !original.has(parent) : parent !== -1))
      throw Error('Invalid recording ancestry')
    const stored = isStored(row.frame) ? readStored(row.frame) : undefined
    // Promote captions and private input metadata in memory. Both the
    // decision and the move must see the original parent, even on a fork.
    const { nextKey, clearLabel } = stored ? { nextKey: row.key, clearLabel: false }
      : await promoteDecision(row, () => original.get(parent)?.frame)
    const playback = stored?.playback ?? historicalMove(offer(parent), {
      rev, side: row.side, key: nextKey, label: clearLabel ? null : row.label,
    })
    if (!validPlaybackMove(playback) || (playback.kind === 'opening' ? rev !== 0 : !rev || playback.actor !== row.side))
      throw Error('Invalid recorded move')
    if (playback.kind === 'legacy') stats.legacy++
    if (playback.kind === 'private') stats.masked++
    if (stored) {
      last = expandArchive(stored, rev, stored.base === undefined ? undefined : previous(parent))
      continue
    }
    // Even a live head becomes immutable. Hash the original offer so recovery
    // can detect stale keys without keeping the menu or any prompt text.
    const source = unpack(row)
    const record = decodeUnpacked(source, true)
    // The archive drops controls. Check required captions on text-only
    // offers too, before discarding the only copy of their action labels.
    if (source.formatVersion === undefined && !isDeepStrictEqual(restoreFrame(compactFrame(record.frame)), record.frame))
      throw Error('Changed recorded captions')
    lastOffer = { rev, record }
    const base = previous(parent)
    const { bytes, base: expected } = archiveStep(record, playback, rev, base)
    const saved = readStored(bytes)
    const { frame, menu } = record
    const offerHash = !frame.corp.winner && menu ? offerFingerprint(frame[frame.corp.decision], menu) : undefined
    if (!sameJSON(saved.playback, playback) || saved.build !== record.build || saved.offer !== offerHash ||
        saved.digest !== record.digest || saved.reversible !== frame.reversible)
      throw Error('Changed recovery metadata')
    last = expandArchive(saved, rev, base)
    if (!sameJSON(last, expected)) throw Error('Changed archived board')
    changes.set(rev, { rev, frame: bytes, key: nextKey, clearLabel })
  }
  return changes
}

// A report can pin a branch without updating matches. Lock the match first,
// then compare the original row versions, including key, parent, report flag
// and indexed label, before writing any dependent patch. An interrupted
// batch rolls back the entire match. Other games can still be upgraded.
async function applyMatch(db: pg.Client, match: Match, rows: Row[], changes: Map<number, Change>) {
  const { id } = match
  await db.query('BEGIN')
  try {
    const locked = await db.query('SELECT 1 FROM matches WHERE id=$1 AND xmin::text=$2 FOR UPDATE NOWAIT', [id, match.version])
    if (!locked.rowCount) {
      await db.query('ROLLBACK')
      return false
    }
    const steps = await db.query(`
      SELECT rev,xmin::text AS version FROM steps WHERE id=$1 AND octet_length(frame)>0 ORDER BY rev FOR UPDATE NOWAIT`, [id])
    const decisions = await db.query(`
      SELECT rev,xmin::text AS version FROM decisions WHERE id=$1 AND rev=ANY($2::int[]) FOR UPDATE NOWAIT`,
      [id, rows.map(row => row.rev)])
    const labels = new Map(decisions.rows.map(d => [d.rev, d.version]))
    if (steps.rows.length !== rows.length || rows.some(({ rev, version, decision }, i) =>
      steps.rows[i].rev !== rev || steps.rows[i].version !== version || (labels.get(rev) ?? null) !== decision)) {
      await db.query('ROLLBACK')
      return false
    }
    const planned = [...changes.values()]
    for (let offset = 0; offset < planned.length; offset += 64) {
      const batch = planned.slice(offset, offset + 64)
      const updated = await db.query<Pick<Row, 'rev' | 'frame' | 'key'>>(`
        UPDATE steps s SET frame=b.frame,key=b.key
        FROM unnest($2::int[], $3::bytea[], $4::text[]) AS b(rev,frame,key)
        WHERE s.id=$1 AND s.rev=b.rev RETURNING s.rev,s.frame,s.key`,
        [id, batch.map(c => c.rev), batch.map(c => c.frame), batch.map(c => c.key)])
      if (updated.rowCount !== batch.length || updated.rows.some(row => {
        const expected = changes.get(row.rev)!
        return row.key !== expected.key || !row.frame.equals(expected.frame)
      })) throw Error('Stored recording differs from its verified replacement')
      const clear = batch.filter(c => c.clearLabel).map(c => c.rev)
      if (clear.length) {
        const result = await db.query(`
          UPDATE decisions SET label=NULL WHERE id=$1 AND rev=ANY($2::int[]) AND label IS NOT NULL`, [id, clear])
        if (result.rowCount !== clear.length) throw Error('Failed to clear redundant decision labels')
      }
    }
    await db.query('COMMIT')
    return true
  } catch (error) {
    await db.query('ROLLBACK')
    if ((error as pg.DatabaseError).code === '55P03') return false
    throw error
  }
}

export async function backfillPlayback(db: pg.Client, { apply = false } = {}) {
  return withRecordingLock(db, apply, async () => {
    if (apply && await hasLegacyReader(db)) throw Error('Drain older game replicas before upgrading recordings')
    const stats = totals()
    let after = ''
    for (;;) {
      const page = await db.query<{ id: string }>(`
        SELECT id FROM matches m WHERE id>$1 AND EXISTS (SELECT 1 FROM steps s WHERE s.id=m.id)
        ORDER BY id LIMIT 64`, [after])
      if (!page.rows.length) return stats
      for (const { id } of page.rows) {
        after = id
        const data = await snapshot(db, id)
        if (!data) continue
        const { match, rows } = data
        stats.scanned += rows.length
        let changes
        try {
          changes = await plan(match, rows, stats)
        } catch {
          // Never log a payload, private caption, or parser error.
          stats.invalid++
          continue
        }
        if (!changes.size) continue
        stats.needsBackfill += changes.size
        for (const row of rows) {
          const change = changes.get(row.rev)
          if (!change) continue
          stats.plannedByteChange += change.frame.length - row.frame.length +
            Buffer.byteLength(change.key ?? '') - Buffer.byteLength(row.key ?? '') -
            (change.clearLabel ? Buffer.byteLength(row.label!) : 0)
        }
        if (apply) {
          if (await applyMatch(db, match, rows, changes)) stats.updated += changes.size
          else stats.busy += changes.size
        }
      }
    }
  })
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  await runRecordingMaintenance('playback', async (db, apply) => {
    const stats = await backfillPlayback(db, { apply })
    if (stats.busy || stats.invalid) process.exitCode = 1
    return stats
  })
}
