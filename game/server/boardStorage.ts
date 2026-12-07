import { deflateSync, inflateSync } from 'node:zlib'
import type { Client } from 'pg'
import { packBoard, playbackBoard, boardFields } from '../engine/playback.ts'
import { applyBoard, boardDelta, type Board } from '../engine/playbackDelta.ts'
import { validPlaybackMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { compactFrame, restoreFrame, restoreView } from '../engine/recordedMessages.ts'
import { promoteFrame } from '../engine/promoteReplay.ts'
import { winLabels } from '../outcomes.ts'
import { compactReplayVersion } from '../protocol.ts'
import type { Frame, View } from '../types.ts'
import type { Recording, Step } from './recording.ts'
import { check } from './validation.ts'

// Distinct from both the recovery schema and the downloadable file format.
// The short prefix lets PostgreSQL stop at a checkpoint without inflating it.
export const storageVersion = 3
export const checkpointInterval = 16
const signature = Buffer.from([0x54, 0x37, storageVersion])
const delta = Buffer.from([...signature, 1])
const independent = Buffer.from([...signature, 0])
const seats = ['corp', 'runner', 'omni', 'spectator'] as const
type Boards = { corp: Board; runner: Board; omni?: Board; spectator?: Board }
export type ArchiveBase = { rev: number; depth: number; boards: Boards }
type Metadata = {
  formatVersion: typeof storageVersion
  digest?: string
  build?: string
  playback: PlaybackMove
}
export type Archived = Metadata & { boards: Boards; depth: number; base?: number; reversible: boolean }
type Live = Metadata & { frame: ReturnType<typeof compactFrame>; menu?: string[] }
export type Stored = Archived | Live
type Row = Pick<Step, 'rev' | 'parent' | 'frame'>
const broken = 'This recording is incomplete.'
const missing = 'This position was removed when the match was rewound.'

export function isStored(bytes: Uint8Array) {
  return signature.every((b, i) => bytes[i] === b)
}

function compress(value: Stored) {
  const header = 'boards' in value && value.depth ? delta : independent
  return Buffer.concat([header, deflateSync(JSON.stringify(value), { level: 6 })])
}

export function readStored(bytes: Uint8Array): Stored {
  check(isStored(bytes), broken)
  const value: Stored = JSON.parse(inflateSync(bytes.subarray(signature.length + 1)).toString())
  check(value?.formatVersion === storageVersion && validPlaybackMove(value.playback), broken)
  if ('boards' in value) {
    check(Number.isInteger(value.depth) && value.depth >= 0 && value.depth < checkpointInterval &&
      bytes[signature.length] === (value.depth ? 1 : 0) && (value.depth ? Number.isSafeInteger(value.base) : value.base === undefined) &&
      value.boards?.corp && value.boards.runner && typeof value.reversible === 'boolean', broken)
  } else check(bytes[signature.length] === 0 && value.frame, broken)
  return value
}

export function encodeLive({ frame, menu, digest, build }: Recording, playback: PlaybackMove) {
  return compress({ formatVersion: storageVersion, frame: compactFrame(frame), menu, digest, build, playback })
}

function mapBoards<T extends { corp: unknown; runner: unknown; omni?: unknown; spectator?: unknown }>(
  source: T, visit: (value: NonNullable<T[typeof seats[number]]>, seat: typeof seats[number]) => Board,
): Boards {
  const result = {} as Boards
  for (const seat of seats) if (source[seat]) result[seat] = visit(source[seat]!, seat)
  return result
}

export function archiveBase({ frame }: Recording, rev: number, depth = 0): ArchiveBase {
  return { rev, depth, boards: mapBoards(frame, view => packBoard(view)) }
}

function archive(boards: Boards, playback: PlaybackMove, reversible: boolean,
    digest: string | undefined, build: string | undefined, previous?: ArchiveBase): Archived {
  // Restart the chain on a perspective change. A new or missing spectator
  // projection must never inherit cards from a different view.
  const patch = previous && previous.depth + 1 < checkpointInterval &&
    seats.every(seat => !!boards[seat] === !!previous.boards[seat])
  return { formatVersion: storageVersion, digest, build, playback, reversible,
    ...(patch ? { depth: previous.depth + 1, base: previous.rev,
      boards: mapBoards(boards, (board, seat) => boardDelta(previous.boards[seat], board)) } : { depth: 0, boards }) }
}

export function encodeArchive(record: Recording, playback: PlaybackMove, previous?: ArchiveBase) {
  const { boards } = archiveBase(record, 0)
  return compress(archive(boards, playback, record.frame.reversible, record.digest, record.build, previous))
}

export function expandArchive(saved: Archived, rev: number, previous?: ArchiveBase): ArchiveBase {
  const { depth, base, boards } = saved
  if (depth) check(previous && previous.rev === base && previous.rev < rev && previous.depth + 1 === depth &&
    seats.every(seat => !!boards[seat] === !!previous.boards[seat]), broken)
  return { rev, depth, boards: mapBoards(boards, (patch, seat) =>
    applyBoard(depth ? previous!.boards[seat] : undefined, patch, boardFields)) }
}

// Before v3 every step was an independent full frame. The only new
// independent frame with an offer is the outstanding live position.
export function unpack({ frame }: Pick<Step, 'frame'>) {
  if (isStored(frame)) {
    const value = readStored(frame)
    check('frame' in value, broken)
    return value
  }
  const value = JSON.parse(inflateSync(frame).toString()) as
    | (Recording & { formatVersion?: undefined })
    | (Omit<Recording, 'frame'> & { formatVersion: typeof compactReplayVersion; frame: ReturnType<typeof compactFrame> })
  check(value?.frame, 'Missing recorded board')
  check(value.formatVersion === undefined || value.formatVersion === compactReplayVersion,
    'This replay format version is unsupported. Try a newer version of Trace Seven.')
  return value
}

export function encodeLiveFromCompact(value: ReturnType<typeof unpack>, playback: PlaybackMove) {
  check(value.formatVersion === compactReplayVersion, broken)
  return compress({ ...value, formatVersion: storageVersion, playback })
}

export function decode(row: Pick<Step, 'frame'>): Recording {
  return decodeUnpacked(unpack(row))
}

export function decodeUnpacked(value: ReturnType<typeof unpack>): Recording {
  const frame = value.formatVersion === undefined ? value.frame : restoreFrame(value.frame)
  if (value.formatVersion !== storageVersion) promoteFrame(frame)
  return { ...value, frame }
}

function restored(board: Board): View {
  // Unchanged zones can be shared by multiple positions in a batch.
  const view = restoreView({ ...structuredClone(board), actions: [] })
  if (view.winCondition && !view.reason) view.reason = winLabels[view.winCondition]
  return view
}

function recording(saved: Archived, { boards }: ArchiveBase): Recording {
  const { digest, build, playback, reversible } = saved
  const frame: Frame = { reversible, corp: restored(boards.corp), runner: restored(boards.runner) }
  if (boards.omni) frame.omni = restored(boards.omni)
  if (boards.spectator) frame.spectator = restored(boards.spectator)
  return { frame, digest, build, playback }
}

// Join missing ancestors only. A whole branch batch usually needs no
// extra rows. A seek follows actual parent links, never rev - 1.
async function readBatch(db: Client, id: string, revisions: number[], basesOnly = false) {
  const rows = new Map<number, Row>()
  if (revisions.length) {
    const result = await db.query<Row>(`
      WITH RECURSIVE line AS (
        SELECT rev,parent,frame,0 AS hops FROM steps WHERE id=$1 AND rev=ANY($2::int[])
        UNION ALL
        SELECT s.rev,s.parent,s.frame,l.hops+1 FROM line l
        JOIN steps s ON s.id=$1 AND s.rev=l.parent
        WHERE substring(l.frame FROM 1 FOR 4)=$3::bytea AND l.hops<$4
          AND l.parent<l.rev AND NOT (l.parent=ANY($2::int[]))
      ) SELECT rev,parent,frame FROM line ORDER BY rev`, [id, revisions, delta, checkpointInterval - 1])
    for (const row of result.rows) rows.set(row.rev, row)
  }
  const bases = new Map<number, ArchiveBase>()
  const requested = new Set(revisions)
  const records = new Map<number, Recording>()
  for (const row of rows.values()) {
    check(row.frame.length, missing)
    const saved = isStored(row.frame) && readStored(row.frame)
    if (saved && 'boards' in saved) {
      check(!saved.depth || saved.base === row.parent, broken)
      const base = expandArchive(saved, row.rev, bases.get(row.parent))
      bases.set(row.rev, base)
      if (!basesOnly && requested.has(row.rev)) records.set(row.rev, recording(saved, base))
    } else if (!basesOnly && requested.has(row.rev)) {
      records.set(row.rev, saved ? decodeUnpacked(saved) : decode(row))
    }
  }
  check(revisions.every(rev => rows.has(rev)), missing)
  return { records, bases }
}

export async function readRecordings(db: Client, id: string, revisions: number[]) {
  return (await readBatch(db, id, revisions)).records
}

// Seal the pending offer in the same transaction as its successor. No
// recovery input or label is needed to compute an archive. Legacy rows
// stay intact until their children have been interpreted by the backfill.
export async function sealHead(db: Client, id: string, rev: number, cached?: ArchiveBase, reportedOnly = false) {
  if (rev < 0) return
  const { rows: [row] } = await db.query<Row>(
    'SELECT rev,parent,frame FROM steps WHERE id=$1 AND rev=$2 AND (NOT $3 OR reported)', [id, rev, reportedOnly])
  if (!row && reportedOnly) return
  check(row?.frame.length, missing)
  if (!isStored(row.frame)) return
  const saved = readStored(row.frame)
  if ('boards' in saved) return (await readBatch(db, id, [rev], true)).bases.get(rev)
  const previous = row.parent < 0 ? undefined : cached?.rev === row.parent ? cached :
    (await readBatch(db, id, [row.parent], true)).bases.get(row.parent)
  const boards = mapBoards(saved.frame, view => playbackBoard(view as View))
  const archived = archive(boards, saved.playback, saved.frame.reversible, saved.digest, saved.build, previous)
  const result = await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2 AND frame=$4',
    [id, rev, compress(archived), row.frame])
  check(result.rowCount === 1, broken)
  return { rev, depth: archived.depth, boards }
}
