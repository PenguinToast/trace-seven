import { createHash } from 'node:crypto'
import { deflateSync, inflateSync } from 'node:zlib'
import type { Client } from 'pg'
import { packBoard, boardFields } from '../engine/playback.ts'
import type { Board } from '../engine/playbackDelta.ts'
import type { Match as Game } from '../engine.ts'
import { validMessageData, type Message } from '../engine/messages.ts'
import { captureFacts, projectFacts, type Facts } from '../engine/observables.ts'
import { applyStateDelta, stateDelta, type StateDelta } from '../engine/stateDelta.ts'
import { validPlaybackMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { type compactFrame, restoreFrame, restoreView } from '../engine/recordedMessages.ts'
import { promoteFrame } from '../engine/promoteReplay.ts'
import { winLabels } from '../outcomes.ts'
import { compactReplayVersion } from '../protocol.ts'
import type { Frame, View } from '../types.ts'
import type { Recording, Step } from './recording.ts'
import { captureEngine, type EngineImage } from './engineState.ts'
import { expandBid, linkBid } from './committedBid.ts'
import { check, isRecord } from './validation.ts'

// Distinct from both the recovery schema and the downloadable file format.
// The prefix distinguishes v3 from independent legacy DEFLATE streams.
export const storageVersion = 3
const signature = Buffer.from([0x54, 0x37, storageVersion])
const seats = ['corp', 'runner', 'omni', 'spectator'] as const
type Boards = { corp: Board; runner: Board; omni?: Board; spectator?: Board }
// Only nonterminal legacy boards without saved decisions may omit playable
// state on a rewindable branch. Keep the distinction through repeated previews.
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

export function isStored(bytes: Uint8Array) {
  return signature.every((b, i) => bytes[i] === b)
}

function compress(value: Archived) {
  return Buffer.concat([signature, deflateSync(JSON.stringify(value), { level: 6 })])
}

export function readStored(bytes: Uint8Array): Archived {
  check(isStored(bytes), broken)
  const value: Archived = JSON.parse(inflateSync(bytes.subarray(signature.length)).toString())
  check(value?.formatVersion === storageVersion && validPlaybackMove(value.playback), broken)
  const { base, delta } = value
  if (value.playback.kind === 'bid') expandBid(delta, value.playback)
  check((base === undefined) === (value.playback.kind === 'opening') &&
    (base === undefined || Number.isSafeInteger(base) && base >= 0) &&
    (base === undefined
      ? Array.isArray(delta) && delta.length === 1 && isRecord(delta[0]) && 'facts' in delta[0]
      : isRecord(delta) || Array.isArray(delta) && delta.length === 0) &&
    typeof value.hash === 'string' && /^[\w-]{43}$/.test(value.hash) && typeof value.reversible === 'boolean' &&
    (value.caption === undefined || validMessageData(value.caption)) &&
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
// the digest. Canonicalize once, after expanding any row-local bid reference.
function positionHash(rev: number, state: Position, header: Header) {
  const { formatVersion, base, build, playback, caption, offer, reversible } = header
  const record = { formatVersion, rev, base, build, playback, caption, offer, reversible, state }
  return createHash('sha256').update(JSON.stringify(record, (_key, value) => ordered(value))).digest('base64url')
}

export function verifyPosition(base: ArchiveBase, saved: Archived) {
  check(positionHash(base.rev, base.state, saved) === saved.hash, broken)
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

export function archiveStep(record: Recording, playback: PlaybackMove, rev: number, previous?: ArchiveBase, game?: Game, playbackOnly?: true) {
  const { frame, menu, build, caption } = record
  check((rev === 0) === (playback.kind === 'opening') &&
    (rev === 0 ? !previous : previous && previous.rev < rev), broken)
  const base = archiveBase(frame, rev)
  if (playbackOnly) {
    check(!game && !frame.corp.winner, broken)
    base.state.playbackOnly = true
  }
  if (game && !game.winner) {
    // Legacy matches stay on their original writer through atomic conversion.
    // A delta must never silently install a new engine snapshot mid-branch.
    check(!rev || previous?.state.engine, broken)
    base.state.engine = captureEngine(game, base.boards)
  }
  const offer = !frame.corp.winner && menu ? offerFingerprint(frame[frame.corp.decision], menu) : undefined
  const wire = playback.kind === 'bid' && base.state.engine
    ? { ...base.state, engine: linkBid(base.state.engine, playback) } : base.state
  const header: Header = { formatVersion: storageVersion, build, playback, caption, offer,
    reversible: frame.reversible, base: previous?.rev }
  const bytes = compress({ ...header, hash: positionHash(rev, base.state, header), delta: stateDelta(previous?.state, wire) })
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
        check(projected.corp && projected.runner &&
          Object.keys(state.facts.board).every(key => boardFields.has(key)), broken)
        boards = { ...projected, corp: projected.corp, runner: projected.runner }
      }
      return boards
    },
  }
}

// Legacy snapshots are self-contained, including the original pending offer.
type LegacyRecording = (Recording & { formatVersion?: undefined })
  | (Omit<Recording, 'frame'> & { formatVersion: typeof compactReplayVersion; frame: ReturnType<typeof compactFrame> })

export function unpack({ frame }: Pick<Step, 'frame'>): LegacyRecording {
  check(!isStored(frame), broken)
  const value = JSON.parse(inflateSync(frame).toString()) as Frame | LegacyRecording
  // A few historical report branches predate the recording envelope.
  // Accept only a complete two-seat frame. Without a digest this position
  // is playback-only, and cannot satisfy a live branch's recovery check.
  if (isRecord(value) && 'corp' in value) {
    check(value.corp?.side === 'corp' && value.runner?.side === 'runner' &&
      typeof value.reversible === 'boolean' &&
      Object.keys(value).every(k => k === 'reversible' || seats.some(side => side === k)), broken)
    return { frame: value } satisfies Recording
  }
  check(value && 'frame' in value && value.frame, 'Missing recorded board')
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
  const { build, playback, caption, reversible } = saved
  const frame: Frame = { reversible, corp: restored(boards.corp), runner: restored(boards.runner) }
  if (boards.omni) frame.omni = restored(boards.omni)
  if (boards.spectator) frame.spectator = restored(boards.spectator)
  return { frame, build, playback, caption }
}

// Follow actual parents, including pinned forks and gaps after rewind.
// A previously materialized parent stops the walk. Legacy rows contain
// their whole frame, so an unconverted prefix needs only its last row.
async function readBatch(db: Client, id: string, revisions: number[], {
  cached, basesOnly, rewindTo,
}: { cached?: ArchiveBase; basesOnly?: boolean; rewindTo?: number } = {}) {
  const records = new Map<number, Recording>()
  if (!revisions.length) return { records, base: cached }
  const { rows } = await db.query<Row>(`
    WITH RECURSIVE line AS (
      SELECT rev,parent,frame FROM steps WHERE id=$1 AND rev=ANY($2::int[])
      UNION
      SELECT s.rev,s.parent,s.frame FROM line l
      JOIN steps s ON s.id=$1 AND s.rev=l.parent
      WHERE l.parent>=0 AND l.parent<l.rev AND l.parent<>$4
        AND substring(l.frame FROM 1 FOR 3)=$3::bytea AND NOT (l.parent=ANY($2::int[]))
    ) SELECT rev,parent,frame FROM line ORDER BY rev`, [id, revisions, signature, cached?.rev ?? -1])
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
    const wanted = requested.delete(rev) && !basesOnly
    if (isStored(row.frame)) {
      const saved = readStored(row.frame)
      check(rev === 0 ? parent === -1 : saved.base === parent, broken)
      base = expandArchive(saved, rev, bases.get(parent))
      if (rev === rewindTo) check(base.state.engine, broken)
      if (wanted) records.set(rev, recording(saved, base))
    } else {
      const record = decode(row)
      if (rev === rewindTo) check(record.digest && record.build && record.menu, broken)
      base = archiveBase(record.frame, rev)
      if (wanted) records.set(rev, record)
    }
    if (lastChild.has(rev)) bases.set(rev, base)
    if (lastChild.get(parent) === rev) bases.delete(parent)
  }
  check(!requested.size, missing)
  return { records, base }
}

export async function readRecordings(db: Client, id: string, revisions: number[], options?: { rewindTo: number }) {
  return (await readBatch(db, id, revisions, options)).records
}

// A reader belongs to one branch. Carry its last board across SQL batches
// and incremental log requests, without exposing the private board to callers.
export function recordingReader(db: Client, id: string) {
  let base: ArchiveBase | undefined
  return async (revisions: number[]) => {
    const batch = await readBatch(db, id, revisions, { cached: base })
    base = batch.base
    return batch.records
  }
}

// Recover the exact recorded parent. A new engine can project different
// facts after a rules update, even when its private state digest agrees.
export async function readArchiveBase(db: Client, id: string, rev: number, cached?: ArchiveBase) {
  const { base } = await readBatch(db, id, [rev], { cached, basesOnly: true })
  check(base?.rev === rev, broken)
  return base
}
