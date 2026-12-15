import type { Client } from 'pg'
import type { AdminReport } from '../admin.ts'
import { guestExpired, openExpired, replayExpired, type Snapshot, type Tape, type PlaybackTape } from '../protocol.ts'
import type { Side } from '../types.ts'
import { matchHistory, type LegacyBookmark } from './history.ts'
import type { Head, Match } from './model.ts'
import { observerSnapshot } from './spectator.ts'
import { check, identifier, type Fields } from './validation.ts'

// The caller checks the account's current role before each read or push.
// Even with viewing disabled, games record both hands and deck orders.
export function adminSnapshot(m: Match, head: Head): Snapshot {
  check(!guestExpired(m) && !openExpired(m) && !replayExpired(m), 'This recording expired.')
  check(head.frame.omni, 'This recording lacks a full-information view.')
  return { ...observerSnapshot(m, head, head.frame.omni), perspective: 'omni', admin: true }
}

export function adminReplay(db: Client, fields: Fields): Promise<Tape>
export function adminReplay(db: Client, fields: Fields, current: true, bookmark?: LegacyBookmark): Promise<PlaybackTape>
export async function adminReplay(db: Client, { match, report }: Fields, current = false, bookmark?: LegacyBookmark) {
  check(identifier(match) && (report === undefined || identifier(report)))
  const { rows } = await db.query<{ data: string }>('SELECT data FROM matches WHERE id=$1', [match])
  check(rows.length, 'This recording is unavailable.')
  const m: Match = JSON.parse(rows[0].data)
  check(!guestExpired(m) && !openExpired(m) && !replayExpired(m), 'This recording expired.')
  let revision: number | undefined
  let near: Side = m.seats.runner.owner === 'AI' ? 'corp' : 'runner'
  if (report !== undefined) {
    // Use the server-validated reference, never a caller-supplied revision.
    // A live game can advance while the player completes the report. Keep
    // those later moves when the line hasn't been abandoned.
    const { rows: [reference] } = await db.query<{
      position: Pick<NonNullable<AdminReport['context']['position']>, 'step' | 'revision' | 'branch' | 'side' | 'perspective'>
      retained: boolean
    }>(`SELECT b.context->'position' AS position, octet_length(s.frame)>0 AS retained
        FROM admin_reports b LEFT JOIN steps s ON s.id=$2 AND s.rev=(b.context#>>'{position,step}')::int
        WHERE b.id=$1 AND b.context#>>'{position,match}'=$2`, [report, match])
    check(reference, 'This report has no position in this match.')
    const { position } = reference
    revision = position.revision ?? position.step
    near = position.perspective === 'corp' || position.perspective === 'runner' ? position.perspective : position.side
    if (m.branch !== position.branch) {
      // A pre-upgrade rewind could remove the replay's final board but
      // leave the earlier decision under the player's cursor intact.
      m.head = reference.retained ? position.step : revision
      m.branch = position.branch
    }
  }
  const history = matchHistory(db)
  const path = await history.timeline(m)
  const reportedMove = revision === undefined ? undefined : path.findIndex(d => d.rev === revision)
  check(reportedMove !== -1, 'The reported position is no longer available.')
  if (current) return history.playbackRecording(m, near, 'omni', path, revision, bookmark)
  const tape = await history.recording(m, near, 'omni', path)
  return reportedMove === undefined ? tape : { ...tape, reportedMove }
}
