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
import { check, isRecord } from './validation.ts'

// Distinct from both the recovery schema and the downloadable file format.
// The prefix distinguishes v3 from independent legacy DEFLATE streams.
export const storageVersion = 3
const signature = Buffer.from([0x54, 0x37, storageVersion])
const seats = ['corp', 'runner', 'omni', 'spectator'] as const
type Boards = { corp: Board; runner: Board; omni?: Board; spectator?: Board }
type Position = { facts: Facts; engine?: EngineImage }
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

// A bid can remain committed across another question. Use the amount in
// this row's private delta when present. A settled bid or playback-only
// row must still stand alone, without looking up a parent or running rules.
function committedBid(delta: StateDelta, { actor, contest }: Extract<PlaybackMove, { kind: 'bid' }>) {
  if (!isRecord(delta) || !isRecord(delta.engine)) return
  const { root, resolution } = delta.engine
  const change = contest === 'psi' ? isRecord(root) && root.sealedBids
    : isRecord(resolution) && resolution.waiting
  // The delta either installs the entire record or patches one amount.
  if (Array.isArray(change) && change.length === 1 && isRecord(change[0])) return change[0][actor]
  const amount = isRecord(change) && change[actor]
  if (Array.isArray(amount) && amount.length === 1) return amount[0]
}

function compress(value: Archived) {
  const { playback } = value
  const stored = playback.kind === 'bid' && committedBid(value.delta, playback) === playback.credits
    ? { ...value, playback: { ...playback, credits: undefined } } : value
  return Buffer.concat([signature, deflateSync(JSON.stringify(stored), { level: 6 })])
}

export function readStored(bytes: Uint8Array): Archived {
  check(isStored(bytes), broken)
  const value: Archived = JSON.parse(inflateSync(bytes.subarray(signature.length)).toString())
  if (value?.playback?.kind === 'bid' && !Object.hasOwn(value.playback, 'credits')) {
    const amount = committedBid(value.delta, value.playback)
    check(typeof amount === 'number', broken)
    value.playback.credits = amount
  }
  check(value?.formatVersion === storageVersion && validPlaybackMove(value.playback), broken)
  const { base, delta } = value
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

// Deltas can reinsert fields in a different order. Hash the materialized
// position, including the pending effects and historical visibility.
function positionHash(state: Position) {
  return createHash('sha256').update(JSON.stringify(state, (_key, value) => ordered(value))).digest('base64url')
}

export function verifyPosition(base: ArchiveBase, saved: Archived) {
  check(positionHash(base.state) === saved.hash, broken)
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

export function archiveStep(record: Recording, playback: PlaybackMove, rev: number, previous?: ArchiveBase, game?: Game) {
  const { frame, menu, build, caption } = record
  check((rev === 0) === (playback.kind === 'opening') &&
    (rev === 0 ? !previous : previous && previous.rev < rev), broken)
  const base = archiveBase(frame, rev)
  if (game && !game.winner) {
    // Legacy matches stay on their original writer through atomic conversion.
    // A delta must never silently install a new engine snapshot mid-branch.
    check(!rev || previous?.state.engine, broken)
    base.state.engine = captureEngine(game, base.boards)
  }
  const offer = !frame.corp.winner && menu ? offerFingerprint(frame[frame.corp.decision], menu) : undefined
  const bytes = compress({ formatVersion: storageVersion, build, playback, caption, offer, reversible: frame.reversible,
    base: previous?.rev, hash: positionHash(base.state), delta: stateDelta(previous?.state, base.state) })
  return { bytes, base }
}

export function expandArchive(saved: Archived, rev: number, previous?: ArchiveBase): ArchiveBase {
  check(rev === 0 ? saved.base === undefined && !previous :
    previous && previous.rev === saved.base && previous.rev < rev, broken)
  const state = applyStateDelta<Position>(previous?.state, saved.delta)
  check(state.facts && (!rev || !state.engine || previous?.state.engine), broken)
  // A seek or cold restore can cross many positions. Only project the
  // requested ones and never retain earlier bases in the lazy getter.
  return materialize(rev, state, saved.hash)
}

function materialize(rev: number, state: Position, hash: string): ArchiveBase {
  let boards: Boards | undefined
  return {
    rev, state,
    get boards() {
      if (!boards) {
        // Playback authorizes a single perspective, so a corrupt visibility
        // mask must fail before any projection leaves this reader.
        check(positionHash(state) === hash, broken)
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
async function readBatch(db: Client, id: string, revisions: number[], cached?: ArchiveBase, basesOnly = false) {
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
      if (wanted) records.set(rev, recording(saved, base))
    } else {
      const record = decode(row)
      base = archiveBase(record.frame, rev)
      if (wanted) records.set(rev, record)
    }
    if (lastChild.has(rev)) bases.set(rev, base)
    if (lastChild.get(parent) === rev) bases.delete(parent)
  }
  check(!requested.size, missing)
  return { records, base }
}

export async function readRecordings(db: Client, id: string, revisions: number[]) {
  return (await readBatch(db, id, revisions)).records
}

// A reader belongs to one branch. Carry its last board across SQL batches
// and incremental log requests, without exposing the private board to callers.
export function recordingReader(db: Client, id: string) {
  let base: ArchiveBase | undefined
  return async (revisions: number[]) => {
    const batch = await readBatch(db, id, revisions, base)
    base = batch.base
    return batch.records
  }
}

// Recover the exact recorded parent. A new engine can project different
// facts after a rules update, even when its private state digest agrees.
export async function readArchiveBase(db: Client, id: string, rev: number, cached?: ArchiveBase) {
  const { base } = await readBatch(db, id, [rev], cached, true)
  check(base?.rev === rev, broken)
  return base
}
