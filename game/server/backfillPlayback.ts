import { isDeepStrictEqual } from 'node:util'
import { pathToFileURL } from 'node:url'
import type pg from 'pg'
import { compactFrame, restoreFrame } from '../engine/recordedMessages.ts'
import { checkPlayable } from '../engine/interruption.ts'
import { validPlaybackMove } from '../engine/playbackMove.ts'
import type { Side } from '../types.ts'
import { releaseNumber, version } from '../version.ts'
import {
  archiveStep, decodeUnpacked, expandArchive,
  isStored, offerFingerprint, readStored, unpack, type ArchiveBase,
} from './boardStorage.ts'
import { captureEngine, outstandingRules } from './engineState.ts'
import { extraCaption } from './decisionCaptions.ts'
import { hasLegacyReader } from './recordingRollout.ts'
import { historicalMove } from './historicalMove.ts'
import { promoteDecision } from './promoteReplays.ts'
import { branchPath } from './history.ts'
import { playableHistory, type Match } from './model.ts'
import { checkLegacyOffer, legacyPlaybackOnly, moveFrom, restoreLegacyOrder } from './legacy/recording.ts'
import { deal, restoreOffer, restorePosition, type Move, type Recording } from './recording.ts'
import { runRecordingMaintenance, withRecordingLock } from './recordingMaintenance.ts'

type Row = {
  rev: number; parent: number; side: Side | null; key: string | null; frame: Buffer
  label: string | null; version: string; decision: string | null
}
type Change = Pick<Row, 'rev' | 'frame'> & { clearLabel: boolean }
type Snapshot = { id: string; version: string; data: string }
type Game = ReturnType<typeof deal>
type Parent = { base: ArchiveBase; frame: Buffer; offer?: Recording; game?: Game }
const totals = () => ({ scanned: 0, needsBackfill: 0, updated: 0, busy: 0, invalid: 0,
  legacy: 0, masked: 0, playbackOnly: 0, plannedByteChange: 0 })

// Release the read snapshot before doing any CPU-intensive work. A single
// match is the unit of conversion, including all retained report branches.
async function snapshot(db: pg.Client, id: string) {
  await db.query('BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY')
  try {
    const { rows: [match] } = await db.query<Snapshot>(`
      SELECT id,xmin::text AS version,data FROM matches WHERE id=$1`, [id])
    const { rows } = await db.query<Row>(`
      SELECT s.rev,s.parent,s.side,s.key,s.frame,d.label,s.xmin::text AS version,d.xmin::text AS decision
      FROM steps s LEFT JOIN decisions d USING (id,rev)
      WHERE s.id=$1 AND octet_length(s.frame)>0 ORDER BY s.rev`, [id])
    await db.query('COMMIT')
    if (match) return { match, rows }
  } catch (error) {
    await db.query('ROLLBACK')
    throw error
  }
}

function sameJSON(a: unknown, b: unknown) {
  if (a === undefined || b === undefined) return a === b
  return isDeepStrictEqual(JSON.parse(JSON.stringify(a)), JSON.parse(JSON.stringify(b)))
}

// A matching menu and recovery digest alone cannot prove the next
// consequence retained its targets, controller, visibility or paid costs.
// Re-encode against the same recorded boards, including on repeat runs.
function checkProgress(base: ArchiveBase, game: Game) {
  const restored = captureEngine(game, base.boards)
  if (!sameJSON(outstandingRules(base.state.engine!), outstandingRules(restored)))
    throw Error('Changed decision, transaction or outstanding effect')
}

function currentOffer(game: Game, match: Match) {
  return offerFingerprint(game.project(game.actingSeat, false, !!match.room), game.menu())
}

// Execute each legacy move once, starting from the restored parent. Every
// child, including a terminal result, exercises the restored decision.
// Keep a separate copy when a later branch still needs the same parent.
function replay(m: Match, prior: Parent | undefined, fork: boolean, side: Row['side'], move: Move | undefined, record: Recording) {
  if (!record.digest) return
  let game: Game
  if (!prior) {
    try { game = deal(m) } catch { return }
  } else {
    if (!prior.game || !side || !move || move.parentDigest !== prior.offer?.digest) return
    game = fork ? restorePosition(prior.base, m) : prior.game
    if (fork) game.copyLegacyAnswers(prior.game)
    try { game.resume(side, move.input) } catch { return }
  }
  if (game.winner !== record.frame.corp.winner) return
  restoreLegacyOrder(game, record.frame)
  if (game.matchesRecoveryDigest(record.digest)) return game
}

async function plan(snapshot: Snapshot, rows: Row[], stats: ReturnType<typeof totals>) {
  const match: Match = JSON.parse(snapshot.data)
  if (match.id !== snapshot.id) throw Error('Invalid recording identity')
  const scope = playableHistory(match)
  const changes = new Map<number, Change>()
  if (!rows.length && !scope) return changes
  if (!rows.some(row => row.rev === match.head)) throw Error('Missing recording head')
  const converted = isStored(rows[0].frame)
  if ((!converted || match.version !== version) && (match.rulesRelease ?? 0) > releaseNumber)
    throw Error('A newer rules release is required')
  // A result does not necessarily close rewind. A pinned report may share
  // the prefix of this branch without being eligible for live recovery.
  const path = new Set(scope && branchPath(rows.slice().reverse(), match.head).map(r => r.rev))
  // Rows are in revision order. Keep a parent only through its last retained
  // child. This expands the shared prefix of reported forks just once, while
  // a linear history needs only the preceding board and its original offer.
  const lastChild = new Map(rows.map(row => [row.parent, row.rev]))
  const parents = new Map<number, Parent>()
  let playbackOnly = 0

  for (const row of rows) {
    const { rev, parent } = row
    const protectedRow = scope && path.has(rev)
    const playable = protectedRow && scope.includes(rev)
    const prior = parents.get(parent)
    if (rev < 0 || (rev ? !prior || parent >= rev : parent !== -1))
      throw Error('Invalid recording ancestry')
    const fork = lastChild.get(parent) !== rev
    if (!fork) parents.delete(parent)
    if (isStored(row.frame) !== converted) throw Error('Mixed recording formats')
    const stored = converted ? readStored(row.frame) : undefined
    // Promote captions and private input metadata in memory. Both the
    // decision and the move must see the original parent, even on a fork.
    const { nextKey, clearLabel } = stored ? { nextKey: row.key, clearLabel: false }
      : await promoteDecision(row, () => prior?.frame)
    const playback = stored?.playback ?? historicalMove(prior?.offer, {
      rev, side: row.side, key: nextKey, label: clearLabel ? null : row.label,
    })
    if (!validPlaybackMove(playback) || (playback.kind === 'opening' ? rev !== 0 : !rev || playback.actor !== row.side))
      throw Error('Invalid recorded move')
    if (playback.kind === 'legacy') stats.legacy++
    if (playback.kind === 'private') stats.masked++
    if (stored) {
      if (row.key !== null || row.label !== null) throw Error('Redundant recorded decision')
      const base = expandArchive(stored, rev, prior?.base)
      // Reading the recorded board verifies the row, even for an archive
      // that can never return to play. A terminal head has no open decision.
      const winner = base.boards.corp.winner
      if (playable && (scope.live || !base.state.playbackOnly)) {
        const game = restoreOffer(base, match, stored)
        checkProgress(base, game)
      }
      if (!base.state.engine && !winner) playbackOnly++
      if (lastChild.has(rev)) parents.set(rev, { base, frame: row.frame })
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
    let move: Move | undefined
    if (nextKey) {
      try { move = moveFrom(nextKey) } catch { /* retired or pre-semantic input */ }
    }
    record.caption = extraCaption(playback, move)
    const game = replay(match, prior, fork, row.side, move, record)
    // A raw, pre-semantic recording never had enough data to resume.
    // Preserve that fact explicitly. A bad digest or a missing v2 engine
    // must never be mistaken for an originally playback-only position.
    const historical = legacyPlaybackOnly(source)
    if (protectedRow && (scope.live || !historical) &&
        (!game || game.winner !== (rev === match.head ? match.winner : undefined)))
      throw Error('Cannot verify live save, rewind target or recorded result')
    if (playable && game) {
      checkPlayable(game)
      checkLegacyOffer(game, record)
    }
    const recordedOnly = !game && !record.frame.corp.winner
    if (recordedOnly) playbackOnly++
    const { bytes, base: expected } = archiveStep(record, playback, rev, prior?.base, game,
      historical && recordedOnly ? true : undefined)
    const saved = readStored(bytes)
    const { frame, menu } = record
    const offerHash = !frame.corp.winner && menu ? offerFingerprint(frame[frame.corp.decision], menu) : undefined
    if (!sameJSON(saved.playback, playback) || !sameJSON(saved.caption, record.caption) ||
        saved.build !== record.build || saved.offer !== offerHash ||
        saved.reversible !== frame.reversible)
      throw Error('Changed recovery metadata')
    const base = expandArchive(saved, rev, prior?.base)
    if (!sameJSON(base, expected)) throw Error('Changed archived board')
    let restored: Game | undefined
    if (game && !game.winner) {
      // Compare live controls and hidden state against the verified legacy
      // execution. Historical board facts may legitimately differ by build.
      restored = restorePosition(base, match)
      if (playable) checkPlayable(restored)
      checkProgress(base, restored)
      restored.copyLegacyAnswers(game)
      const current = currentOffer(game, match)
      if (!restored.matchesRecoveryDigest(record.digest) || current !== currentOffer(restored, match) ||
          (saved.build === version && current !== saved.offer))
        throw Error('Changed playable position')
    }
    if (lastChild.has(rev)) parents.set(rev, { base, frame: row.frame, offer: record, game: restored })
    changes.set(rev, { rev, frame: bytes, clearLabel: row.label !== null })
  }
  stats.playbackOnly += playbackOnly
  return changes
}

// A report can pin a branch without updating matches. Lock the match first,
// then compare the original row versions, including key, parent, report flag
// and indexed label, before writing any dependent patch. An interrupted
// batch rolls back the entire match. Other games can still be upgraded.
async function applyMatch(db: pg.Client, match: Snapshot, rows: Row[], changes: Map<number, Change>) {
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
        UPDATE steps s SET frame=b.frame,key=NULL
        FROM unnest($2::int[], $3::bytea[]) AS b(rev,frame)
        WHERE s.id=$1 AND s.rev=b.rev RETURNING s.rev,s.frame,s.key`,
        [id, batch.map(c => c.rev), batch.map(c => c.frame)])
      if (updated.rowCount !== batch.length || updated.rows.some(row => {
        const expected = changes.get(row.rev)!
        return row.key !== null || !row.frame.equals(expected.frame)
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
      // A missing opening must not disappear from the audit. For history
      // already removed by retention, use the page's own consistent read
      // instead of opening another transaction for every expired result.
      const page = await db.query<{ id: string; version: string; empty: string | null }>(`
        SELECT id,xmin::text AS version,
          CASE WHEN NOT EXISTS (SELECT 1 FROM steps s WHERE s.id=m.id) THEN m.data END AS empty
        FROM matches m WHERE id>$1 ORDER BY id LIMIT 64`, [after])
      if (!page.rows.length) return stats
      for (const { id, version, empty } of page.rows) {
        after = id
        const data = empty === null ? await snapshot(db, id) : { match: { id, version, data: empty }, rows: [] }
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
          stats.plannedByteChange += change.frame.length - row.frame.length - Buffer.byteLength(row.key ?? '') -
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
