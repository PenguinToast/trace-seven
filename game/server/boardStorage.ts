import { createHash } from 'node:crypto'
import { archiveSlice } from './queues.ts'
import { deflateSync, inflateSync } from 'node:zlib'
import type { Client, QueryResultRow } from 'pg'
import { packBoard } from '../engine/playback.ts'
import { restoreLog } from '../engine/logMessages.ts'
import { readBoard, type Board } from '../engine/playbackDelta.ts'
import type { Match as Game } from '../engine.ts'
import { recordedMessage, validMessageData, type Message } from '../engine/messages.ts'
import { captureFacts, projectFacts, type Facts } from '../engine/observables.ts'
import { applyStateDelta, stateDelta, type StateDelta } from '../engine/stateDelta.ts'
import { readPlaybackMove, validPlaybackMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { checkStoredBoard } from '../engine/replayBoard.ts'
import { restoreView, stripViewMessages } from '../engine/recordedMessages.ts'
import { winLabels } from '../outcomes.ts'
import type { Frame, View } from '../types.ts'
import type { Recording, Step } from './recording.ts'
import { captureEngine, type EngineImage } from './engineState.ts'
import { check, isRecord } from './validation.ts'
import { annotateStep, traceStep, tracingActive } from './tracing.ts'

// Distinct from both the recovery schema and the downloadable file format.
export const storageVersion = 3
const signature = Buffer.from([0x54, 0x37, storageVersion])
const seats = ['corp', 'runner', 'omni', 'spectator'] as const
type Boards = { corp: Board; runner: Board; omni?: Board; spectator?: Board }
// Only nonterminal legacy boards without saved decisions may omit playable
// state on a rewindable branch. They remain viewable after conversion.
type Position = { facts: Facts; engine?: EngineImage; playbackOnly?: true }
export type ArchiveBase = { rev: number; boards: Boards; state: Position }
export type Archived = {
  formatVersion: typeof storageVersion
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

function compress(value: Archived) {
  return Buffer.concat([signature, deflateSync(JSON.stringify(value), { level: 6 })])
}

export function readStored(bytes: Uint8Array): Archived {
  check(signature.every((b, i) => bytes[i] === b), broken)
  const value: Archived = JSON.parse(inflateSync(bytes.subarray(signature.length)).toString())
  check(value?.formatVersion === storageVersion, broken)
  // Validate but preserve the exact header for positionHash.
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

function ordered(value: unknown): unknown {
  if (!isRecord(value)) return value
  return Object.fromEntries(Object.keys(value).sort().map(k => [k, value[k]]))
}

type Header = Omit<Archived, 'hash' | 'delta'>

// One checksum catches reconstruction and attribution mistakes. PostgreSQL
// is trusted. Nothing mutable on the match (sharing, retention, head) enters
// the digest.
function positionHash(rev: number, state: Position, header: Header, sorted?: WeakMap<object, unknown>) {
  const { formatVersion, base, build, playback, caption, offer, reversible } = header
  const record = { formatVersion, rev, base, build, playback, caption, offer, reversible, state }
  const json = sorted ? JSON.stringify(canonical(record, sorted)) : JSON.stringify(record, (_key, value) => ordered(value))
  return createHash('sha256').update(json).digest('base64url')
}

// Stored deltas share unchanged JSON subtrees. During a read, sort each
// immutable subtree only once. The digest still covers the entire position.
function canonical(value: unknown, sorted: WeakMap<object, unknown>): unknown {
  if (!value || typeof value !== 'object') return value
  const hit = sorted.get(value)
  if (hit) return hit
  const result = Array.isArray(value) ? value.map(item => canonical(item, sorted))
    : Object.fromEntries(Object.keys(value).sort().map(key => [key, canonical((value as Board)[key], sorted)]))
  sorted.set(value, result)
  return result
}

export function verifyPosition(base: ArchiveBase, saved: Archived) {
  check(positionHash(base.rev, base.state, saved) === saved.hash, broken)
}

export function encodePosition(header: Header, rev: number, state: Position, previous?: ArchiveBase) {
  check(header.base === previous?.rev, broken)
  return compress({ ...header, hash: positionHash(rev, state, header), delta: stateDelta(previous?.state, state) })
}

// A build can change the price or order of an unchosen option without
// changing the private game state. Bind the ordered semantic identities to
// what the actor saw. Ignore object key order and redundant message data.
export function offerFingerprint(view: View, menu: string[]) {
  const offer = JSON.stringify([view.decision, menu, view.prompt, view.actions], (key, value) => {
    if (key === 'message' || key.endsWith('Message') || key === 'defaultDecline') return
    return ordered(value)
  })
  return createHash('sha256').update(offer).digest().subarray(0, 16).toString('base64url')
}

// Legacy recordings and retired branches can still be watched when their
// effect handlers are unavailable. Only verified games are playable.
export function archiveBase(frame: Frame, rev: number): ArchiveBase {
  const boards = {} as Boards
  for (const seat of seats) if (frame[seat]) boards[seat] = packBoard(frame[seat]!)
  return { rev, boards, state: { facts: captureFacts(boards) } }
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
  const header: Header = { formatVersion: storageVersion, build, playback, caption, offer,
    reversible: frame.reversible, base: previous?.rev }
  const bytes = encodePosition(header, rev, base.state, previous)
  return { bytes, base }
}

export function expandArchive(saved: Archived, rev: number, previous?: ArchiveBase): ArchiveBase {
  check(rev === 0 ? saved.base === undefined && !previous :
    previous && previous.rev === saved.base && previous.rev < rev, broken)
  const state = applyStateDelta<Position>(previous?.state, saved.delta)
  check(state.facts && (!rev || !state.engine || previous?.state.engine), broken)
  // A seek or cold restore can cross many positions. Only project the
  // requested ones and never retain earlier bases in the lazy getter.
  check(state.playbackOnly === undefined || (state.playbackOnly === true && !state.engine), broken)
  const { hash, delta, ...header } = saved
  return materialize(rev, state, hash, header)
}

function checkedBoard(input: Board) {
  const board = { ...readBoard(input), actions: [] } as unknown as View
  checkStoredBoard(board)
  stripViewMessages(board)
  const { actions, ...compact } = board
  return compact
}

function materialize(rev: number, state: Position, hash: string, header: Header): ArchiveBase {
  let boards: Boards | undefined
  return {
    rev, state,
    get boards() {
      if (!boards) {
        // Playback authorizes a single perspective, so a corrupt visibility
        // mask must fail before any projection leaves this reader.
        check(positionHash(rev, state, header) === hash, broken)
        const projected = projectFacts(state.facts)
        for (const seat of seats) if (projected[seat]) projected[seat] = checkedBoard(projected[seat])
        check(projected.corp && projected.runner, broken)
        boards = { ...projected, corp: projected.corp, runner: projected.runner }
      }
      return boards
    },
  }
}

function restored(board: Board): View {
  // Unchanged zones can be shared by multiple positions in a batch.
  const view = restoreView({ ...structuredClone(board), actions: [] })
  if (view.winCondition && !view.reason) view.reason = winLabels[view.winCondition]
  return view
}

function recording(saved: Archived, { boards }: ArchiveBase): Recording {
  const { playback, caption, reversible } = saved
  const frame: Frame = { reversible, corp: restored(boards.corp), runner: restored(boards.runner) }
  if (boards.omni) frame.omni = restored(boards.omni)
  if (boards.spectator) frame.spectator = restored(boards.spectator)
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

// Follow actual parents, including pinned forks and gaps after rewind.
// A cached parent stops the walk across consecutive batches.
type Project<T> = (saved: Archived, base: ArchiveBase) => T
export type Reconstruction = { steps: number; cold: boolean }

async function readBatch<T>(db: Client, id: string, revisions: number[], project?: Project<T>, {
  cached, rewindTo, work, cooperative,
}: { cached?: ArchiveBase; rewindTo?: number; work?: Reconstruction; cooperative?: boolean } = {}) {
  if (!revisions.length) return { records: new Map<number, T>(), base: cached }
  const { rows } = await queryArchive<Row>(db, `
    WITH RECURSIVE line AS (
      SELECT rev,parent,frame FROM steps WHERE id=$1 AND rev=ANY($2::int[])
      UNION
      SELECT s.rev,s.parent,s.frame FROM line l
      JOIN steps s ON s.id=$1 AND s.rev=l.parent
      WHERE l.parent>=0 AND l.parent<l.rev AND l.parent<>$3
        AND NOT (l.parent=ANY($2::int[]))
    ) SELECT rev,parent,frame FROM line ORDER BY rev`, [id, revisions, cached?.rev ?? -1])
  return traceStep('game.expand', () => expandRows(rows, revisions, project, cached, rewindTo, work, cooperative))
}

async function expandRows<T>(rows: Row[], revisions: number[], project?: Project<T>, cached?: ArchiveBase,
  rewindTo?: number, work?: Reconstruction, cooperative?: boolean) {
  const records = new Map<number, T>()
  const requested = new Set(revisions)
  // Keep only live branch tips. A seek may traverse thousands of deltas
  // but a linear path needs just one materialized parent at a time.
  const lastChild = new Map(rows.map(row => [row.parent, row.rev]))
  const bases = new Map<number, ArchiveBase>()
  if (cached) bases.set(cached.rev, cached)
  let base: ArchiveBase | undefined
  const pause = cooperative && archiveSlice()
  for (const row of rows) {
    if (pause) await pause()
    const { rev, parent } = row
    check(row.frame.length, missing)
    const wanted = requested.delete(rev)
    const saved = readStored(row.frame)
    check(rev === 0 ? parent === -1 : saved.base === parent, broken)
    base = expandArchive(saved, rev, bases.get(parent))
    if (rev === rewindTo) check(base.state.engine, broken)
    if (wanted && project) records.set(rev, project(saved, base))
    if (lastChild.has(rev)) bases.set(rev, base)
    if (lastChild.get(parent) === rev) bases.delete(parent)
  }
  check(!requested.size, missing)
  // A short log page can still expand the full ancestry back to the deal.
  // Count actual rows across batches, including unprojected ancestors.
  if (work) {
    work.steps += rows.length
    work.cold ||= rows[0].rev === 0
  }
  return { records, base }
}

export async function readRecordings(db: Client, id: string, revisions: number[], options?: { rewindTo: number }) {
  return (await readBatch(db, id, revisions, recording, options)).records
}

// A reader belongs to one branch. Carry its last board across SQL batches
// and incremental log requests, without exposing the private board to callers.
function batchReader<T>(db: Client, id: string, project: Project<T>) {
  let base: ArchiveBase | undefined
  return async (revisions: number[], work?: Reconstruction) => {
    const batch = await readBatch(db, id, revisions, project, { cached: base, work, cooperative: true })
    base = batch.base
    return batch.records
  }
}

export function recordingReader(db: Client, id: string) {
  return batchReader(db, id, recording)
}

// A log needs one compact perspective. Verify the original visibility
// masks before projecting, then filter unknown fields on the fresh copy.
export function logReader(db: Client, id: string, side: keyof Boards) {
  const sorted = new WeakMap<object, unknown>()
  return batchReader(db, id, (saved, { rev, state }) => {
    check(positionHash(rev, state, saved, sorted) === saved.hash, broken)
    const raw = projectFacts(state.facts, side)[side]
    check(raw, 'Public log unavailable')
    const board = checkedBoard(raw)
    check(board.logMessages, broken)
    // Validate compact lines even for pages sent without expanding the board.
    const messages = board.logMessages.map(restoreLog)
    return { board, messages, playback: readPlaybackMove(saved.playback), caption: saved.caption && recordedMessage(saved.caption) }
  })
}

// Recover the exact recorded parent. A new engine can project different
// facts after a rules update.
export async function readArchiveBase(db: Client, id: string, rev: number, cached?: ArchiveBase) {
  const { base } = await readBatch(db, id, [rev], undefined, { cached })
  check(base?.rev === rev, broken)
  return base
}
