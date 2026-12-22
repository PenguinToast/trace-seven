import type { Client } from 'pg'
import { eventRewind } from '../engine/eventWindow.ts'
import { advanceTotals, finishTotals, type StatsView, type TotalsState } from '../engine/matchStats.ts'
import { readPlaybackMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { guestExpired, replayExpired, sides } from '../protocol.ts'
import type { Side } from '../types.ts'
import { seatProjection } from './boardStorage.ts'
import { visitBranch } from './archiveBranch.ts'
import { checkSeatView, savedScorecards, type Match, type Scorecards } from './model.ts'
import { cursor, expandCounts, nativeScores } from './nativeScores.ts'
import { timelineReader } from './timeline.ts'
import { check } from './validation.ts'

export type Backfill = { id: string; xmin: string; scorecards: Scorecards }

// The binary counters live only in the per-revision cache. Old references,
// saved results and seat-specific responses all use the same JSON totals.
export type Counts = Record<Side, TotalsState> | Float64Array

export function countPosition(previous: Counts | undefined, views: Record<Side, StatsView>, move: PlaybackMove): Counts | undefined {
  // Only an opening can start a complete count. Never report a cold tail.
  if (!previous && move.kind !== 'opening') return
  if (previous && move.kind === 'preference') return previous
  if (nativeScores && (!previous || previous instanceof Float64Array)) {
    const next = nativeScores(previous, views, move)
    if (next) return next
  }
  // A caption-indexed recording or oversized event window can switch to
  // the reference implementation without rescanning earlier decisions.
  if (previous instanceof Float64Array) previous = expandCounts(previous)
  return {
    corp: advanceTotals(previous?.corp, views.corp, move),
    runner: advanceTotals(previous?.runner, views.runner, move),
  }
}

export function scorecards(branch: number, counts: Counts): Scorecards {
  if (counts instanceof Float64Array) counts = expandCounts(counts)
  return { branch, corp: finishTotals(counts.corp), runner: finishTotals(counts.runner) }
}

// A missing prefix or older result needs a branch scan. Use the worker's
// read snapshot and stream checked positions without building either tape.
export async function recoverTotals(db: Client, id: string): Promise<Backfill | undefined> {
  const { rows } = await db.query<{ data: string; xmin: string }>(
    'SELECT data,xmin::text FROM matches WHERE id=$1', [id])
  if (!rows.length) return
  const m: Match = JSON.parse(rows[0].data)
  if (!m.winner || guestExpired(m) || replayExpired(m) || savedScorecards(m)) return
  const path = await timelineReader(db).timeline(m)
  check(path[0]?.rev === 0 && path.at(-1)?.rev === m.head)
  let counts: Counts | undefined
  const project = seatProjection()
  await visitBranch(db, id, path, (d, saved, base) => {
    const move = readPlaybackMove(saved.playback)
    check(d.rev === 0 ? move.kind === 'opening' : move.kind !== 'opening' && move.actor === d.side)
    const boards = project(saved, base)
    for (const side of sides) {
      const view = boards[side]
      const previous = counts instanceof Float64Array ? cursor(counts, side) : counts?.[side]
      checkSeatView(view, side)
      check(d.rev === m.head ? view.winner === m.winner : !view.winner)
      check(!previous || (view.turn >= previous.turn && !eventRewind(previous, view)))
    }
    counts = countPosition(counts, boards, move)
  })
  check(counts)
  return { id, xmin: rows[0].xmin, scorecards: scorecards(m.branch, counts) }
}

// Locks only the short write. A vote, rewind, expiry, or another replica's
// backfill invalidates the snapshot.
export async function saveTotals(db: Client, { id, xmin, scorecards }: Backfill) {
  const { rows } = await db.query<{ data: string }>(
    'SELECT data FROM matches WHERE id=$1 AND xmin=$2::xid FOR UPDATE SKIP LOCKED', [id, xmin])
  if (!rows.length) return
  const m: Match = JSON.parse(rows[0].data)
  if (!m.winner || m.branch !== scorecards.branch || guestExpired(m) || replayExpired(m)) return
  m.scorecards = scorecards
  await db.query('UPDATE matches SET data=$2 WHERE id=$1', [id, JSON.stringify(m)])
}
