import { isDeepStrictEqual } from 'node:util'
import { pathToFileURL } from 'node:url'
import type pg from 'pg'
import { validPlaybackMove } from '../engine/playbackMove.ts'
import type { Side } from '../types.ts'
import {
  archiveBase, checkpointInterval, decodeUnpacked, encodeArchive, encodeLiveFromCompact, expandArchive,
  isStored, readStored, storageVersion, unpack, type ArchiveBase,
} from './boardStorage.ts'
import { hasLegacyReader } from './recordingRollout.ts'
import { historicalMove } from './historicalMove.ts'
import type { Recording } from './recording.ts'
import { runRecordingMaintenance, withRecordingLock } from './recordingMaintenance.ts'

type Row = {
  rev: number; parent: number; side: Side | null; key: string | null; frame: Buffer
  label: string | null; version: string; decision: string | null
}
type Match = { id: string; version: string; head: number; finished: boolean }
const totals = () => ({ scanned: 0, needsBackfill: 0, updated: 0, busy: 0, invalid: 0,
  unpromoted: 0, legacy: 0, masked: 0, plannedByteChange: 0 })

// Release the read snapshot before doing any CPU-intensive work. A single
// match is the unit of conversion, including all retained report branches.
async function snapshot(db: pg.Client, id: string) {
  await db.query('BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY')
  try {
    const { rows: [match] } = await db.query<Match>(`
      SELECT id,xmin::text AS version,(data::json->>'head')::int AS head,
        data::json->>'winner' IS NOT NULL AS finished FROM matches WHERE id=$1`, [id])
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

function plan(match: Match, rows: Row[], stats: ReturnType<typeof totals>) {
  const original = new Map(rows.map(row => [row.rev, row]))
  if (!original.has(match.head)) throw Error('Missing recording head')
  const changes = new Map<number, Buffer>()
  // Keep the original offer for the next move, even after its corresponding
  // board has been archived. Forks may still need the older, untouched bytes.
  let lastOffer: { rev: number; record: Recording } | undefined
  function offer(rev: number) {
    if (lastOffer?.rev === rev) return lastOffer.record
    const row = original.get(rev)
    if (!row) return
    const saved = isStored(row.frame) ? readStored(row.frame) : unpack(row)
    if (!('boards' in saved)) return decodeUnpacked(saved)
  }

  // Only the preceding archive is kept expanded. When a fork jumps back to
  // an earlier parent, follow the converted bytes to its nearest checkpoint.
  let last: ArchiveBase | undefined
  function previous(rev: number, limit = checkpointInterval): ArchiveBase | undefined {
    if (rev === -1) return
    if (last?.rev === rev) return last
    const row = original.get(rev)
    if (!row || limit <= 0) throw Error('Missing archive base')
    const saved = readStored(changes.get(rev) ?? row.frame)
    if (!('boards' in saved)) return
    return expandArchive(saved, rev, saved.depth ? previous(row.parent, limit - 1) : undefined)
  }

  for (const row of rows) {
    const { rev, parent } = row
    if (rev < 0 || (rev ? parent < 0 || parent >= rev || !original.has(parent) : parent !== -1))
      throw Error('Invalid recording ancestry')
    const source = isStored(row.frame) ? readStored(row.frame) : unpack(row)
    if (source.formatVersion === undefined) {
      stats.unpromoted++
      return new Map<number, Buffer>()
    }
    const playback = source.formatVersion === storageVersion ? source.playback : historicalMove(offer(parent), row)
    if (!validPlaybackMove(playback) || (playback.kind === 'opening' ? rev !== 0 : !rev || playback.actor !== row.side))
      throw Error('Invalid recorded move')
    if (playback.kind === 'legacy') stats.legacy++
    if (playback.kind === 'private') stats.masked++
    if ('boards' in source) {
      last = expandArchive(source, rev, source.depth ? previous(parent) : undefined)
      continue
    }
    if (!match.finished && rev === match.head) {
      if (source.formatVersion !== storageVersion) {
        const bytes = encodeLiveFromCompact(source, playback)
        if (!sameJSON(readStored(bytes), { ...source, formatVersion: storageVersion, playback }))
          throw Error('Changed live offer')
        changes.set(rev, bytes)
      }
      lastOffer = { rev, record: decodeUnpacked(source) }
      continue
    }
    const record = decodeUnpacked(source)
    lastOffer = { rev, record }
    const base = previous(parent)
    const bytes = encodeArchive(record, playback, base)
    const saved = readStored(bytes)
    if (!('boards' in saved) || !sameJSON(saved.playback, playback) || saved.build !== record.build ||
        saved.digest !== record.digest || saved.reversible !== record.frame.reversible)
      throw Error('Changed recovery metadata')
    last = expandArchive(saved, rev, base)
    if (!sameJSON(last, archiveBase(record, rev, last.depth))) throw Error('Changed archived board')
    changes.set(rev, bytes)
  }
  return changes
}

// A report can pin a branch without updating matches. Lock the match first,
// then compare the original row versions, including key, parent, report flag
// and indexed label, before writing any dependent patch. An interrupted
// batch rolls back the entire match. Other games can still be upgraded.
async function applyMatch(db: pg.Client, match: Match, rows: Row[], changes: Map<number, Buffer>) {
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
    const frames = [...changes]
    for (let offset = 0; offset < frames.length; offset += 64) {
      const batch = frames.slice(offset, offset + 64)
      const updated = await db.query<{ rev: number; frame: Buffer }>(`
        UPDATE steps s SET frame=b.frame FROM unnest($2::int[], $3::bytea[]) AS b(rev,frame)
        WHERE s.id=$1 AND s.rev=b.rev RETURNING s.rev,s.frame`, [id, batch.map(([rev]) => rev), batch.map(([, frame]) => frame)])
      if (updated.rowCount !== batch.length || updated.rows.some(row => !row.frame.equals(changes.get(row.rev)!)))
        throw Error('Stored recording differs from its verified replacement')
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
          changes = plan(match, rows, stats)
        } catch {
          // Never log a payload, private caption, or parser error.
          stats.invalid++
          continue
        }
        if (!changes.size) continue
        stats.needsBackfill += changes.size
        for (const row of rows) stats.plannedByteChange += (changes.get(row.rev)?.length ?? row.frame.length) - row.frame.length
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
    if (stats.busy || stats.invalid || stats.unpromoted) process.exitCode = 1
    return stats
  })
}
