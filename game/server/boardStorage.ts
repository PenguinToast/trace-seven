import { createHash } from 'node:crypto'
import type { Client, QueryResultRow } from 'pg'
import { packBoard } from '../engine/playback.ts'
import { readLogEntry, restoreLog, type StructuredLog } from '../engine/logMessages.ts'
import { readBoard, type Board } from '../engine/playbackDelta.ts'
import type { Match as Game } from '../engine.ts'
import { recordedMessage, validMessageData, type Message } from '../engine/messages.ts'
import { captureFacts, factReader, projectFacts, type Facts } from '../engine/observables.ts'
import { readPlaybackMove, validPlaybackMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { checkStoredBoard, storedBoardReader } from '../engine/replayBoard.ts'
import { restoreView, stripViewMessages } from '../engine/recordedMessages.ts'
import { winLabels } from '../outcomes.ts'
import type { Frame, View } from '../types.ts'
import type { Recording, Step } from './recording.ts'
import { captureEngine } from './engineState.ts'
import { check } from './validation.ts'
import { annotateStep, traceStep, traceSync, tracingActive } from './tracing.ts'
import { jsonEncoder } from '../stableJSON.ts'
import {
  boardVerifier, broken, encodePosition, expandPosition, readStored, storageVersion, verifyPosition,
  type Archived, type ArchivePosition, type Header,
} from './positionCodec.ts'

export { encodePosition, readStored, storageVersion, verifyPosition, type Archived }
const seats = ['corp', 'runner', 'omni', 'spectator'] as const
type Boards = { corp: Board; runner: Board; omni?: Board; spectator?: Board }
export type ArchiveBase = ArchivePosition & { boards: Boards }
type Row = Pick<Step, 'rev' | 'parent' | 'frame'>
const missing = 'This position was removed when the match was rewound.'

// A build can change the price or order of an unchosen option without
// changing the private game state. Bind the ordered semantic identities to
// what the actor saw. Ignore object key order and redundant message data.
const encodeOffer = jsonEncoder({ omit: key => key === 'message' || key.endsWith('Message') || key === 'defaultDecline' })
export function offerFingerprint(view: View, menu: string[]) {
  const offer = encodeOffer([view.decision, menu, view.prompt, view.actions])
  return createHash('sha256').update(offer).digest().subarray(0, 16).toString('base64url')
}

// Legacy recordings and retired branches can still be watched when their
// effect handlers are unavailable. Only verified games are playable.
export function archiveBase(frame: Frame, rev: number): ArchiveBase {
  const boards = {} as Boards
  for (const seat of seats) if (frame[seat]) boards[seat] = packBoard(frame[seat]!)
  return { rev, formatVersion: storageVersion, boards, state: { facts: captureFacts(boards) } }
}

export function archiveStep(record: { frame: Frame; menu?: string[]; build?: string; caption?: Message }, playback: PlaybackMove, rev: number, previous?: ArchiveBase, game?: Game, playbackOnly?: true) {
  const { frame, menu, build, caption } = record
  // Only an imported file can lack move facts.
  check(validPlaybackMove(playback) && playback.kind !== 'legacy' &&
    (caption === undefined || validMessageData(caption)), broken)
  check((rev === 0) === (playback.kind === 'opening') &&
    (rev === 0 ? !previous : previous && previous.rev < rev), broken)
  const base = archiveBase(frame, rev)
  if (playbackOnly) {
    check(!game && !frame.corp.winner, broken)
    base.state.playbackOnly = true
  }
  if (game && !game.winner) {
    // A delta must never silently install a new engine snapshot mid-branch.
    check(!rev || previous?.state.engine, broken)
    base.state.engine = captureEngine(game, base.boards)
  }
  const offer = !frame.corp.winner && menu ? offerFingerprint(frame[frame.corp.decision], menu) : undefined
  base.formatVersion = previous?.formatVersion ?? storageVersion
  const header: Header = { formatVersion: base.formatVersion, build, playback, caption, offer,
    reversible: frame.reversible, base: previous?.rev }
  const bytes = encodePosition(header, rev, base.state, previous)
  return { bytes, base }
}

function checkedBoard(input: Board, validate = checkStoredBoard, cleanLine?: (entry: StructuredLog) => StructuredLog) {
  const board = { ...readBoard(input), actions: [] } as unknown as View
  validate(board)
  stripViewMessages(board, cleanLine)
  const { actions, ...compact } = board
  return compact
}

export function expandArchive(saved: Archived, rev: number, previous?: ArchiveBase): ArchiveBase {
  const position = expandPosition(saved, rev, previous)
  // The lazy verifier only needs the header. Do not retain decoded deltas.
  const { delta, engineDelta, ...header } = saved
  let boards: Boards | undefined
  return {
    ...position,
    get boards() {
      if (!boards) {
        // Verify the visibility masks before restoring any seat.
        verifyPosition(position, header)
        const projected = projectFacts(position.state.facts)
        for (const seat of seats) if (projected[seat]) projected[seat] = checkedBoard(projected[seat])
        check(projected.corp && projected.runner, broken)
        boards = { ...projected, corp: projected.corp, runner: projected.runner }
      }
      return boards
    },
  }
}

// Convert the original position, including unknown fields and retired rules.
// Keep the verified v3 parent for other children on retained forks.
export function convertPosition(rev: number, saved: Archived, parent?: ArchiveBase) {
  check(saved.formatVersion === 3 && saved.engineHash === undefined && saved.engineDelta === undefined, broken)
  const base = expandArchive(saved, rev, parent)
  verifyPosition(base, saved)
  const { hash, delta, ...header } = saved
  const bytes = encodePosition({ ...header, formatVersion: 4 }, rev, base.state, parent)
  return { bytes, base }
}

function restored(board: Board): View {
  const view = restoreView({ ...board, actions: [] })
  if (view.winCondition && !view.reason) view.reason = winLabels[view.winCondition]
  return view
}

function recording(saved: Archived, { boards }: ArchiveBase): Recording {
  const { playback, caption, reversible } = saved
  // Recovery retains the compact boards. Only restore captions on copies.
  const frame: Frame = { reversible, corp: restored(structuredClone(boards.corp)), runner: restored(structuredClone(boards.runner)) }
  if (boards.omni) frame.omni = restored(structuredClone(boards.omni))
  if (boards.spectator) frame.spectator = restored(structuredClone(boards.spectator))
  return { frame, playback: readPlaybackMove(playback), caption: caption && recordedMessage(caption) }
}

// Keep statement text, arguments and saved boards out of traces.
export function queryArchive<T extends QueryResultRow>(db: Client, sql: string, params: unknown[]) {
  if (!tracingActive()) return db.query<T>(sql, params)
  return traceStep('db.archive_read', async () => {
    const result = await db.query<T>(sql, params)
    annotateStep({ rows: result.rows.length })
    return result
  })
}

// Recovery can ask for arbitrary revisions, including pinned forks, without
// a timeline. Follow their actual parents until reaching a cached base.
async function readBatch(db: Client, id: string, revisions: number[], {
  restore, cached, rewindTo,
}: { restore?: boolean; cached?: ArchiveBase; rewindTo?: number }) {
  const records = new Map<number, Recording>()
  if (!revisions.length) return { records, base: cached }
  const { rows } = await queryArchive<Row>(db, `
    WITH RECURSIVE line AS (
      SELECT rev,parent,frame FROM steps WHERE id=$1 AND rev=ANY($2::int[])
      UNION
      SELECT s.rev,s.parent,s.frame FROM line l
      JOIN steps s ON s.id=$1 AND s.rev=l.parent
      WHERE l.parent>=0 AND l.parent<l.rev AND l.parent<>$3
        AND NOT (l.parent=ANY($2::int[]))
    ) SELECT rev,parent,frame FROM line ORDER BY rev`, [id, revisions, cached?.rev ?? -1])
  return traceSync('game.expand', () => {
    const requested = new Set(revisions)
    // Keep only live branch tips. A seek may traverse thousands of deltas
    // but a linear path needs just one materialized parent at a time.
    const lastChild = new Map(rows.map(row => [row.parent, row.rev]))
    const bases = new Map<number, ArchiveBase>()
    if (cached) bases.set(cached.rev, cached)
    let base: ArchiveBase | undefined
    for (const row of rows) {
      const { rev, parent } = row
      check(row.frame.length, missing)
      const wanted = requested.delete(rev)
      const saved = readStored(row.frame)
      check(rev === 0 ? parent === -1 : saved.base === parent, broken)
      base = expandArchive(saved, rev, bases.get(parent))
      if (rev === rewindTo) check(base.state.engine, broken)
      if (wanted && restore) records.set(rev, recording(saved, base))
      if (lastChild.has(rev)) bases.set(rev, base)
      if (lastChild.get(parent) === rev) bases.delete(parent)
    }
    check(!requested.size, missing)
    return { records, base }
  })
}

export async function readRecordings(db: Client, id: string, revisions: number[], options?: { rewindTo: number }) {
  return (await readBatch(db, id, revisions, { restore: true, ...options })).records
}

// Rolling windows retain many of the same entries at different indices.
function reuseLines(read: (entry: StructuredLog) => StructuredLog) {
  const lines = new WeakMap<StructuredLog, StructuredLog>()
  return (entry: StructuredLog) => {
    let line = lines.get(entry)
    if (!line) lines.set(entry, line = read(entry))
    return line
  }
}

// Only the expanded replay restores captions in place. It needs independent
// nested objects even when consecutive positions share the same facts.
function projection(side: keyof Boards, kind: 'archive' | 'replay' | 'log') {
  const compact = kind !== 'replay'
  const unavailable = kind === 'log' ? 'Public log unavailable' : 'This recording lacks that perspective'
  const verify = boardVerifier()
  const view = compact ? factReader(side) : (facts: Facts) => projectFacts(facts, side)[side]
  const validate = compact ? storedBoardReader() : checkStoredBoard
  const cleanLine = compact ? reuseLines(readLogEntry) : undefined
  return (saved: Archived, position: ArchivePosition) => {
    const chars = verify(saved, position)
    const { state } = position
    // Storage requires both player bits (corp = 1, runner = 2).
    check((state.facts.audience & 3) === 3, broken)
    const raw = view(state.facts)
    check(raw, unavailable)
    return { board: checkedBoard(raw, validate, cleanLine), chars }
  }
}

export function archiveProjection(side: keyof Boards) {
  const project = projection(side, 'archive')
  return (saved: Archived, base: ArchivePosition) => project(saved, base).board
}

export function replayProjection(side: keyof Boards) {
  const project = projection(side, 'replay')
  return (saved: Archived, base: ArchivePosition) => ({
    view: restored(project(saved, base).board),
    playback: readPlaybackMove(saved.playback),
    caption: saved.caption && recordedMessage(saved.caption),
  })
}

export function logProjection(side: keyof Boards) {
  const project = projection(side, 'log')
  const restore = reuseLines(restoreLog)
  return (saved: Archived, base: ArchivePosition) => {
    const { board, chars } = project(saved, base)
    check(board.logMessages, broken)
    // Validate compact lines even for pages sent without expanding the board.
    const messages = board.logMessages.map(restore)
    return { board, chars, messages, playback: readPlaybackMove(saved.playback), caption: saved.caption && recordedMessage(saved.caption) }
  }
}

// Recover the exact recorded parent. A new engine can project different
// facts after a rules update.
export async function readArchiveBase(db: Client, id: string, rev: number, cached?: ArchiveBase) {
  const { base } = await readBatch(db, id, [rev], { cached })
  check(base?.rev === rev, broken)
  return base
}
