import { createHash } from 'node:crypto'
import { deflateSync, inflateSync } from 'node:zlib'
import type { Client } from 'pg'
import { packBoard, boardFields } from '../engine/playback.ts'
import { applyBoard, boardDelta, type Board } from '../engine/playbackDelta.ts'
import { validPlaybackMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { type compactFrame, restoreFrame, restoreView } from '../engine/recordedMessages.ts'
import { promoteFrame } from '../engine/promoteReplay.ts'
import { winLabels } from '../outcomes.ts'
import { compactReplayVersion } from '../protocol.ts'
import type { Frame, View } from '../types.ts'
import type { Recording, Step } from './recording.ts'
import { check } from './validation.ts'

// Distinct from both the recovery schema and the downloadable file format.
// The short prefix lets PostgreSQL stop at a checkpoint without inflating it.
export const storageVersion = 3
// Writer policy only. A reader follows the recorded bases regardless of
// how frequently a particular writer chose to start an independent board.
export const checkpointInterval = 32
const signature = Buffer.from([0x54, 0x37, storageVersion])
const delta = Buffer.from([...signature, 1])
const independent = Buffer.from([...signature, 0])
const seats = ['corp', 'runner', 'omni', 'spectator'] as const
type Boards = { corp: Board; runner: Board; omni?: Board; spectator?: Board }
export type ArchiveBase = { rev: number; depth: number; boards: Boards }
export type Archived = {
  formatVersion: typeof storageVersion
  digest?: string
  build?: string
  playback: PlaybackMove
  offer?: string
  boards: Boards
  base?: number
  reversible: boolean
}
type Row = Pick<Step, 'rev' | 'parent' | 'frame'>
const broken = 'This recording is incomplete.'
const missing = 'This position was removed when the match was rewound.'

export function isStored(bytes: Uint8Array) {
  return signature.every((b, i) => bytes[i] === b)
}

function compress(value: Archived) {
  const header = value.base === undefined ? independent : delta
  return Buffer.concat([header, deflateSync(JSON.stringify(value), { level: 6 })])
}

export function readStored(bytes: Uint8Array): Archived {
  check(isStored(bytes), broken)
  const value: Archived = JSON.parse(inflateSync(bytes.subarray(signature.length + 1)).toString())
  check(value?.formatVersion === storageVersion && validPlaybackMove(value.playback), broken)
  const { base } = value
  check(bytes[signature.length] === (base === undefined ? 0 : 1) &&
    (base === undefined || Number.isSafeInteger(base) && base >= 0) &&
    value.boards?.corp && value.boards.runner && typeof value.reversible === 'boolean' &&
    (value.offer === undefined || typeof value.offer === 'string' && /^[\w-]{22}$/.test(value.offer)), broken)
  return value
}

// A build can change the price or order of an unchosen option without
// changing the private game state. Bind the ordered semantic identities to
// what the actor saw. Ignore object key order and redundant message data.
export function offerFingerprint(view: View, menu: string[]) {
  const offer = JSON.stringify([view.decision, menu, view.prompt, view.actions], (key, value) => {
    if (key === 'message' || key.endsWith('Message') || key === 'defaultDecline') return
    if (!value || typeof value !== 'object' || Array.isArray(value)) return value
    return Object.fromEntries(Object.keys(value).sort().map(k => [k, value[k]]))
  })
  return createHash('sha256').update(offer).digest().subarray(0, 16).toString('base64url')
}

function mapBoards<T extends { corp: unknown; runner: unknown; omni?: unknown; spectator?: unknown }>(
  source: T, visit: (value: NonNullable<T[typeof seats[number]]>, seat: typeof seats[number]) => Board,
): Boards {
  const result = {} as Boards
  for (const seat of seats) if (source[seat]) result[seat] = visit(source[seat]!, seat)
  return result
}

// Return the same detached projection used to compute the patch. The next
// move on this engine can use it without rereading or rewriting the row.
export function archiveStep(record: Recording, playback: PlaybackMove, rev: number, previous?: ArchiveBase, interval = checkpointInterval) {
  const { frame, menu, digest, build } = record
  const boards = mapBoards(frame, view => packBoard(view))
  // Restart at a legacy boundary or a change of available perspectives.
  // Never inherit hidden information from a different view.
  const patch = previous && previous.depth + 1 < interval &&
    seats.every(seat => !!boards[seat] === !!previous.boards[seat])
  const depth = patch ? previous.depth + 1 : 0
  const offer = !frame.corp.winner && menu ? offerFingerprint(frame[frame.corp.decision], menu) : undefined
  const bytes = compress({ formatVersion: storageVersion, digest, build, playback, offer, reversible: frame.reversible,
    base: patch ? previous.rev : undefined,
    boards: patch ? mapBoards(boards, (board, seat) => boardDelta(previous.boards[seat], board)) : boards })
  return { bytes, base: { rev, depth, boards } }
}

export function expandArchive(saved: Archived, rev: number, previous?: ArchiveBase): ArchiveBase {
  const { base, boards } = saved
  const source = base === undefined ? undefined : previous
  if (base !== undefined) check(source && source.rev === base && source.rev < rev &&
    seats.every(seat => !!boards[seat] === !!source.boards[seat]), broken)
  return { rev, depth: source ? source.depth + 1 : 0, boards: mapBoards(boards, (patch, seat) =>
    applyBoard(source?.boards[seat], patch, boardFields)) }
}

// Legacy snapshots are self-contained, including the original pending offer.
export function unpack({ frame }: Pick<Step, 'frame'>) {
  check(!isStored(frame), broken)
  const value = JSON.parse(inflateSync(frame).toString()) as
    | (Recording & { formatVersion?: undefined })
    | (Omit<Recording, 'frame'> & { formatVersion: typeof compactReplayVersion; frame: ReturnType<typeof compactFrame> })
  check(value?.frame, 'Missing recorded board')
  check(value.formatVersion === undefined || value.formatVersion === compactReplayVersion,
    'This replay format version is unsupported. Try a newer version of Trace Seven.')
  return value
}

export function decode(row: Pick<Step, 'frame'>): Recording {
  return decodeUnpacked(unpack(row))
}

export function decodeUnpacked(value: ReturnType<typeof unpack>, verify = false): Recording {
  const frame = value.formatVersion === undefined ? value.frame : restoreFrame(value.frame)
  promoteFrame(frame, verify)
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
async function readBatch(db: Client, id: string, revisions: number[], basesOnly = false, cached?: ArchiveBase) {
  const rows = new Map<number, Row>()
  if (revisions.length) {
    const result = await db.query<Row>(`
      WITH RECURSIVE line AS (
        SELECT rev,parent,frame FROM steps WHERE id=$1 AND rev=ANY($2::int[])
        UNION ALL
        SELECT s.rev,s.parent,s.frame FROM line l
        JOIN steps s ON s.id=$1 AND s.rev=l.parent
        WHERE substring(l.frame FROM 1 FOR 4)=$3::bytea AND l.parent<>$4
          AND l.parent<l.rev AND NOT (l.parent=ANY($2::int[]))
      ) SELECT rev,parent,frame FROM line ORDER BY rev`, [id, revisions, delta, cached?.rev ?? -1])
    for (const row of result.rows) rows.set(row.rev, row)
  }
  const bases = new Map<number, ArchiveBase>()
  if (cached) bases.set(cached.rev, cached)
  const requested = new Set(revisions)
  const records = new Map<number, Recording>()
  for (const row of rows.values()) {
    check(row.frame.length, missing)
    if (isStored(row.frame)) {
      const saved = readStored(row.frame)
      check(saved.base === undefined || saved.base === row.parent, broken)
      const base = expandArchive(saved, row.rev, bases.get(row.parent))
      bases.set(row.rev, base)
      if (!basesOnly && requested.has(row.rev)) records.set(row.rev, recording(saved, base))
    } else if (!basesOnly && requested.has(row.rev)) {
      records.set(row.rev, decode(row))
    }
  }
  check(revisions.every(rev => rows.has(rev)), missing)
  return { records, bases }
}

export async function readRecordings(db: Client, id: string, revisions: number[]) {
  return (await readBatch(db, id, revisions)).records
}

// On a cold writer, recover the exact recorded parent. Re-projecting the
// current engine could apply a delta to a different board after an update.
export async function readArchiveBase(db: Client, id: string, rev: number, cached?: ArchiveBase) {
  return (await readBatch(db, id, [rev], true, cached)).bases.get(rev)
}
