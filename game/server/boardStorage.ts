import { createHash } from 'node:crypto'
import { deflateSync, inflateSync } from 'node:zlib'
import type { Client, QueryResultRow } from 'pg'
import { packBoard } from '../engine/playback.ts'
import { compactLog, readLogEntry, restoreLog, type StructuredLog } from '../engine/logMessages.ts'
import { readBoard, type Board } from '../engine/playbackDelta.ts'
import type { Match as Game } from '../engine.ts'
import { recordedMessage, validMessageData, type Message } from '../engine/messages.ts'
import { captureFacts, factReader, projectFacts, retainCaption, type Facts } from '../engine/observables.ts'
import { applyStateDelta, stateDelta, type StateDelta } from '../engine/stateDelta.ts'
import { readPlaybackMove, validPlaybackMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { checkStoredBoard, storedBoardReader } from '../engine/replayBoard.ts'
import { restoreView, stripViewMessages } from '../engine/recordedMessages.ts'
import { wireTerms } from '../engine/choices.ts'
import { stableJSON } from '../stableJSON.ts'
import { positionEncoder } from './positionJSON.ts'
import { nativeRecord } from './nativeRecord.ts'
import { unpackPosition } from './packedPosition.ts'
import { winLabels } from '../outcomes.ts'
import { validRecordedAt } from '../protocol.ts'
import type { Frame, View } from '../types.ts'
import type { Recording, Step } from './recording.ts'
import { captureEngine, type EngineImage } from '../engine/restore/engineState.ts'
import { check, Invalid, isRecord } from './validation.ts'
import { annotateStep, traceStep, traceSync, tracingActive, verificationTotals } from './tracing.ts'

// Distinct from both the recovery schema and the downloadable file format.
export const storageVersion = 3
const signature = Buffer.from([0x54, 0x37, storageVersion])
const seats = ['corp', 'runner', 'omni', 'spectator'] as const
type PackedBoard = Omit<ReturnType<typeof packBoard>, 'log'>
type Boards = { corp: PackedBoard; runner: PackedBoard; omni?: PackedBoard; spectator?: PackedBoard }
// A nonterminal board without recovery state can still be watched after
// legacy conversion or when the window to reopen a match closes.
type Position = { facts: Facts; engine?: EngineImage; playbackOnly?: true; recordedAt?: number }
export type ArchiveBase = { rev: number; boards: Boards; state: Position }
export type Archived = {
  formatVersion: typeof storageVersion
  requires?: string[]
  build?: string
  playback: PlaybackMove
  caption?: Message
  offer?: string
  delta: StateDelta
  hash: string
  base?: number
  reversible: boolean
}
type Row = Pick<Step, 'rev' | 'parent' | 'frame'>
const broken = 'This recording is incomplete.'
const missing = 'This position was removed when the match was rewound.'

// Logical v3 has no mandatory extensions. Never interpret an unsupported
// requirement as optional metadata, including during the fallback write.
function checkFormat(header: Pick<Archived, 'formatVersion' | 'requires'>) {
  check(header?.formatVersion === storageVersion && (header.requires === undefined ||
    Array.isArray(header.requires) && header.requires.length === 0), broken)
}

function compress(value: Archived) {
  return Buffer.concat([signature, deflateSync(JSON.stringify(value), { level: 6 })])
}

export function readStored(bytes: Uint8Array): Archived {
  // The binary envelope stores the same logical v3 delta. Keep the checks
  // and digest shared across both formats and on mixed-version branches.
  let value: Archived
  if (bytes[2] === 4 || bytes[2] === 5) {
    try { value = unpackPosition(bytes) as Archived }
    catch { throw new Invalid(broken) }
  } else {
    check(signature.every((b, i) => bytes[i] === b), broken)
    value = JSON.parse(inflateSync(bytes.subarray(signature.length)).toString())
  }
  checkFormat(value)
  // Validate but preserve the exact header for the position checksum.
  readPlaybackMove(value.playback)
  if (value.caption !== undefined) recordedMessage(value.caption)
  const { base, delta } = value
  check((base === undefined) === (value.playback.kind === 'opening') &&
    (base === undefined || Number.isSafeInteger(base) && base >= 0) &&
    (base === undefined
      ? Array.isArray(delta) && delta.length === 1 && isRecord(delta[0]) && 'facts' in delta[0]
      : isRecord(delta) || Array.isArray(delta) && delta.length === 0) &&
    typeof value.hash === 'string' && /^[\w-]{43}$/.test(value.hash) && typeof value.reversible === 'boolean' &&
    (value.offer === undefined || typeof value.offer === 'string' && /^[\w-]{22}$/.test(value.offer)), broken)
  return value
}

type Header = Omit<Archived, 'hash' | 'delta'>

// Keep these fields aligned with trace7_archive::wire::POSITION_FIELDS.
// Optional envelope metadata is outside the digest. All state, including
// any new fields that this reader does not interpret, remains covered.
export function positionRecord(rev: number, state: Position, header: Header) {
  const { formatVersion, base, build, playback, caption, offer, reversible } = header
  return { formatVersion, rev, base, build, playback, caption, offer, reversible, state }
}

function digest(json: string | Uint8Array) {
  return createHash('sha256').update(json).digest('base64url')
}

function checkPosition(rev: number, state: Position, header: Header, hash: string, canonical?: ReturnType<typeof positionEncoder>) {
  const totals = verificationTotals()
  const start = totals ? performance.now() : 0
  const record = positionRecord(rev, state, header)
  const json = canonical ? canonical(record) : stableJSON(record)
  const encoded = totals ? performance.now() : 0
  check(digest(typeof json === 'string' ? json : json.bytes) === hash, broken)
  if (totals) {
    const end = performance.now()
    totals.verified_steps++
    totals.verify_us += Math.round((end - start) * 1000)
    totals.digest_us += Math.round((end - encoded) * 1000)
  }
  return typeof json === 'string' ? json.length : json.chars
}

export function verifyPosition(base: ArchiveBase, saved: Archived) {
  checkPosition(base.rev, base.state, saved, saved.hash)
}

export function encodePosition(header: Header, rev: number, state: Position, previous?: Pick<ArchiveBase, 'rev' | 'state'>,
  canonical?: ReturnType<typeof positionEncoder>) {
  checkFormat(header)
  check(header.base === previous?.rev, broken)
  const record = positionRecord(rev, state, header)
  const hash = digest(canonical ? canonical(record).bytes : stableJSON(record))
  return compress({ ...header, hash, delta: stateDelta(previous?.state, state) })
}

// Keep the original immutable parent for verifying children, including
// reported forks. Write the original facts without normalizing them.
export function playbackCompactor() {
  const canonical = positionEncoder()
  function strip({ engine, ...state }: Position): Position {
    if (engine) state.playbackOnly = true
    return state
  }
  return (saved: Archived, rev: number, previous?: ArchiveBase) => {
    const base = expandArchive(saved, rev, previous)
    checkPosition(rev, base.state, saved, saved.hash, canonical)
    const { hash, delta, offer, ...header } = saved
    const parent = previous && { rev: previous.rev, state: strip(previous.state) }
    const state = strip(base.state)
    // Preserve optional metadata when rewriting a newer envelope. The
    // writer selects the same fixed digest fields as positionRecord.
    const input = { ...header, rev, state }
    const bytes = nativeRecord?.(input, parent?.state)
      ?? encodePosition(header, rev, state, parent, canonical)
    return { base, bytes }
  }
}

// The engine projects one action per private identity. Bind the actual
// terms to that identity before sorting alternatives. Never sort a sequence
// the player has already chosen (deck order, scheduled triggers or payments).
// V3 archives that hashed the old rendered menu are still verified verbatim
// by checkPosition. Restore reissues their live offer without rewriting history.
export function offerFingerprint(view: View, menu: string[]) {
  check(menu.length === view.actions.length, broken)
  const choices = menu.map((id, i) => {
    const a = view.actions[i]
    return stableJSON([id, a.kind, wireTerms(a), a.keepTurnPass, a.passOnApproach])
  }).sort()
  const { funding, programInstall, pickProgress, reaction, psiBid, traceBid } = view
  const offer = stableJSON([
    'rules/1', view.decision, choices,
    // The choice itself identifies the open account. The saved allocation
    // retains its debit sequence independently of these displayed balances.
    funding && [funding.cost, funding.restriction,
      funding.sources.map(s => stableJSON([s.kind, s.uid, s.total, s.assigned])).sort()],
    programInstall && [programInstall.target, programInstall.memory, programInstall.maxMemory,
      programInstall.credits, programInstall.cost,
      programInstall.programs.map(p => stableJSON([p.uid, p.host, p.memory, p.discount, p.credits])).sort()],
    pickProgress && [pickProgress.limit, pickProgress.picked, pickProgress.orderedPrints],
    view.pickGroup?.distinct || undefined, reaction?.queued,
    psiBid && [psiBid.uid, psiBid.copiedFrom, psiBid.available],
    traceBid && [traceBid.uid, traceBid.base, traceBid.link, traceBid.runnerFirst, traceBid.corp, traceBid.runner],
  ])
  return createHash('sha256').update(offer).digest().subarray(0, 16).toString('base64url')
}

// Legacy recordings and retired branches can still be watched when their
// effect handlers are unavailable. Only verified games are playable.
export function archiveBase(frame: Frame, rev: number, previous?: ArchiveBase): ArchiveBase {
  const boards = {} as Boards
  const parent = previous && savedLines.get(previous)
  const lines: SeatLogs = {}
  for (const seat of seats) {
    const view = frame[seat]
    if (!view) continue
    const next = lines[seat] = new WeakMap<StructuredLog, SavedLine>()
    boards[seat] = packBoard(view, saveLog(parent?.[seat], next))
  }
  const base = { rev, boards, state: { facts: captureFacts(boards) } }
  savedLines.set(base, lines)
  return base
}

// Only the immediate parent's same-seat log can contribute a retained
// line. A line may have the same caption but a different private cause.
type SavedLine = { snapshot: StructuredLog; compact: ReturnType<typeof compactLog> }
type Window = WeakMap<StructuredLog, SavedLine>
type SeatLogs = Partial<Record<keyof Boards, Window>>
const savedLines = new WeakMap<ArchiveBase, SeatLogs>()

// Live projections may change in place. Require the same keys in the same
// order, including optional fields that disappear from the stored JSON.
function identical(a: unknown, b: unknown): boolean {
  if (a === b) return true
  if (!a || !b || typeof a !== 'object' || typeof b !== 'object' || Array.isArray(a) !== Array.isArray(b)) return false
  if (Array.isArray(a) && a.length !== (b as unknown[]).length) return false
  const left = Object.keys(a), right = Object.keys(b)
  if (left.length !== right.length) return false
  for (let i = 0; i < left.length; i++) {
    const key = left[i]
    if (key !== right[i] || !identical((a as Board)[key], (b as Board)[key])) return false
  }
  return true
}

function saveLog(old: Window | undefined, lines: Window) {
  return (line: StructuredLog) => {
    let saved = old?.get(line)
    if (!saved || !identical(line, saved.snapshot)) {
      const snapshot = structuredClone(line)
      saved = { snapshot, compact: retainCaption(compactLog(snapshot)) }
    }
    lines.set(line, saved)
    return saved.compact
  }
}

// Hash synchronously before the next write reuses the buffer. Live objects
// may change between moves, so only reuse key layouts and scalar encodings.
const liveEncoder = positionEncoder('live')

export function archiveStep(record: { frame: Frame; menu?: string[]; build?: string; caption?: Message; recordedAt?: number }, playback: PlaybackMove, rev: number, previous?: ArchiveBase, game?: Game, playbackOnly?: true) {
  const { frame, menu, build, caption } = record
  // Only an imported file can lack move facts.
  check(validPlaybackMove(playback) && playback.kind !== 'legacy' && validRecordedAt(record.recordedAt) &&
    (caption === undefined || validMessageData(caption)), broken)
  check((rev === 0) === (playback.kind === 'opening') &&
    (rev === 0 ? !previous : previous && previous.rev < rev), broken)
  const base = archiveBase(frame, rev, previous)
  // State fields are covered by the existing position checksum, even on
  // readers that predate this timestamp. Keep wall time out of the engine.
  if (record.recordedAt !== undefined) base.state.recordedAt = record.recordedAt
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
  const header: Header = { formatVersion: storageVersion, build, playback, caption, offer,
    reversible: frame.reversible, base: previous?.rev }
  const bytes = nativeRecord?.(positionRecord(rev, base.state, header), previous?.state)
    ?? encodePosition(header, rev, base.state, previous, liveEncoder)
  return { bytes, base }
}

export function expandArchive(saved: Archived, rev: number, previous?: Pick<ArchiveBase, 'rev' | 'state'>): ArchiveBase {
  check(rev === 0 ? saved.base === undefined && !previous :
    previous && previous.rev === saved.base && previous.rev < rev, broken)
  const state = applyStateDelta<Position>(previous?.state, saved.delta)
  check(state.facts && validRecordedAt(state.recordedAt) && (!rev || !state.engine || previous?.state.engine), broken)
  // A seek or cold restore can cross many positions. Only project the
  // requested ones and never retain earlier bases in the lazy getter.
  check(state.playbackOnly === undefined || (state.playbackOnly === true && !state.engine), broken)
  return materializePosition(rev, state, saved)
}

export function materializePosition(rev: number, state: Position, saved: Archived) {
  const { hash, delta, ...header } = saved
  return materialize(rev, state, hash, header)
}

function checkedBoard(input: Board, validate = checkStoredBoard, cleanLine?: (entry: StructuredLog) => StructuredLog) {
  const board = { ...readBoard(input), actions: [] } as unknown as View
  validate(board)
  stripViewMessages(board, cleanLine)
  const { actions, ...compact } = board
  return compact
}

// Call only after checking the checksum of the complete position. Both
// archive readers use the same rules for opening a live, private board.
export function verifiedBoards(state: Position): Boards {
  const projected = projectFacts(state.facts)
  check(projected.corp && projected.runner, broken)
  const all: Boards = { corp: checkedBoard(projected.corp), runner: checkedBoard(projected.runner) }
  if (projected.omni) all.omni = checkedBoard(projected.omni)
  if (projected.spectator) all.spectator = checkedBoard(projected.spectator)
  return all
}

function materialize(rev: number, state: Position, hash: string, header: Header): ArchiveBase {
  let boards: Boards | undefined
  return {
    rev, state,
    get boards() {
      if (!boards) {
        // Verify the visibility masks before restoring any seat.
        checkPosition(rev, state, header, hash)
        boards = verifiedBoards(state)
      }
      return boards
    },
  }
}

function restored(board: Board): View {
  const view = restoreView({ ...board, actions: [] })
  if (view.winCondition && !view.reason) view.reason = winLabels[view.winCondition]
  return view
}

function recording(saved: Archived, { boards, state }: ArchiveBase): Recording {
  const { playback, caption, reversible } = saved
  // Recovery retains the compact boards. Only restore captions on copies.
  const frame: Frame = { reversible, corp: restored(structuredClone(boards.corp)), runner: restored(structuredClone(boards.runner)) }
  if (boards.omni) frame.omni = restored(structuredClone(boards.omni))
  if (boards.spectator) frame.spectator = restored(structuredClone(boards.spectator))
  return { frame, recordedAt: state.recordedAt, playback: readPlaybackMove(playback), caption: caption && recordedMessage(caption) }
}

export function expandRecording(bytes: Uint8Array, rev: number, previous?: Pick<ArchiveBase, 'rev' | 'state'>) {
  const saved = readStored(bytes)
  return recording(saved, expandArchive(saved, rev, previous))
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
// Projected objects can be shared only within a single immutable branch
// and viewer. Never cache live engine or editable legacy playback objects.
export function projectedBoardReader(compact = true) {
  const validate = compact ? storedBoardReader() : checkStoredBoard
  const cleanLine = compact ? reuseLines(readLogEntry) : undefined
  return (board: Board) => checkedBoard(board, validate, cleanLine)
}

function boardReader(side: keyof Boards, kind: 'archive' | 'replay' | 'log') {
  const compact = kind !== 'replay'
  const unavailable = kind === 'log' ? 'Public log unavailable' : 'This recording lacks that perspective'
  const view = compact ? factReader(side) : (facts: Facts) => projectFacts(facts, side)[side]
  const read = projectedBoardReader(compact)
  return (facts: Facts) => {
    const raw = view(facts)
    check(raw, unavailable)
    return read(raw)
  }
}

function checkedProjection<T>(read: (facts: Facts, chars: number) => T) {
  const canonical = positionEncoder()
  return (saved: Archived, { rev, state }: ArchiveBase) => {
    const chars = checkPosition(rev, state, saved, saved.hash, canonical)
    // Storage v3 requires both player bits (corp = 1, runner = 2).
    check((state.facts.audience & 3) === 3, broken)
    return read(state.facts, chars)
  }
}

function projection(side: keyof Boards, kind: 'archive' | 'replay' | 'log') {
  const read = boardReader(side, kind)
  return checkedProjection((facts, chars) => ({ board: read(facts), chars }))
}

export function seatProjection() {
  const corp = boardReader('corp', 'archive'), runner = boardReader('runner', 'archive')
  return checkedProjection(facts => ({ corp: corp(facts), runner: runner(facts) }))
}

export function archiveProjection(side: keyof Boards) {
  const project = projection(side, 'archive')
  return (saved: Archived, base: ArchiveBase) => project(saved, base).board
}

export function replayProjection(side: keyof Boards) {
  const project = projection(side, 'replay')
  return (saved: Archived, base: ArchiveBase) => ({
    view: restored(project(saved, base).board),
    playback: readPlaybackMove(saved.playback),
    caption: saved.caption && recordedMessage(saved.caption),
  })
}

export function logProjection(side: keyof Boards) {
  const project = projection(side, 'log')
  const restore = reuseLines(restoreLog)
  return (saved: Archived, base: ArchiveBase) => {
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
