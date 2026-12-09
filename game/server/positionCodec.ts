import { createHash } from 'node:crypto'
import { deflateSync, inflateSync } from 'node:zlib'
import { recordedMessage, type Message } from '../engine/messages.ts'
import type { Facts } from '../engine/observables.ts'
import { readPlaybackMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { applyStateDelta, stateDelta, type StateDelta } from '../engine/stateDelta.ts'
import type { EngineImage } from './engineState.ts'
import { legacyPositionJSON } from './legacyPositionJSON.ts'
import { jsonEncoder, stableJSON } from '../stableJSON.ts'
import { check, isRecord } from './validation.ts'

// New matches stay on v3. Only a converted opening opts a branch into v4.
export const storageVersion = 3
type Version = 3 | 4
export type Position = { facts: Facts; engine?: EngineImage; playbackOnly?: true }
export type ArchivePosition = { rev: number; state: Position; formatVersion: Version }
export type Header = {
  formatVersion: Version
  build?: string
  playback: PlaybackMove
  caption?: Message
  offer?: string
  base?: number
  reversible: boolean
}
export type Archived = Header & {
  hash: string
  delta: StateDelta
  engineHash?: string
  engineDelta?: StateDelta
}
export const broken = 'This recording is incomplete.'
const validHash = (hash: unknown) => typeof hash === 'string' && /^[\w-]{43}$/.test(hash)
const deflate = (value: unknown) => deflateSync(JSON.stringify(value), { level: 6 })
const inflate = (bytes: Uint8Array) => JSON.parse(inflateSync(bytes).toString())
const digest = (json: string) => createHash('sha256').update(json).digest('base64url')

// A v4 frame contains two independent zlib streams. The board stream
// includes the header, its own delta and the expected engine digest.
// Replay readers never decompress or apply private engine deltas.
function decode(bytes: Uint8Array, engine: boolean): Archived {
  const format = bytes[2]
  check(bytes[0] === 0x54 && bytes[1] === 0x37 && (format === 3 || format === 4), broken)
  let value: Archived
  if (format === 3) value = inflate(bytes.subarray(3))
  else {
    check(bytes.length >= 7, broken)
    const end = 7 + new DataView(bytes.buffer, bytes.byteOffset, bytes.length).getUint32(3)
    check(end > 7 && end <= bytes.length, broken)
    value = inflate(bytes.subarray(7, end))
    check(value && value.engineDelta === undefined &&
      (end < bytes.length ? validHash(value.engineHash) : value.engineHash === undefined), broken)
    if (engine && value.engineHash) value.engineDelta = inflate(bytes.subarray(end))
  }
  check(value?.formatVersion === format, broken)
  // Validate without rewriting metadata used by the checksum.
  readPlaybackMove(value.playback)
  if (value.caption !== undefined) recordedMessage(value.caption)
  const { base, delta } = value
  check((base === undefined) === (value.playback.kind === 'opening') &&
    (base === undefined || Number.isSafeInteger(base) && base >= 0) &&
    (base === undefined
      ? Array.isArray(delta) && delta.length === 1 && isRecord(delta[0]) && 'facts' in delta[0]
      : isRecord(delta) || Array.isArray(delta) && delta.length === 0) &&
    validHash(value.hash) && typeof value.reversible === 'boolean' &&
    (value.offer === undefined || typeof value.offer === 'string' && /^[\w-]{22}$/.test(value.offer)), broken)
  return value
}

export function readStored(bytes: Uint8Array) { return decode(bytes, true) }

function boardState({ engine, ...state }: Position) { return state }

function record({ formatVersion, base, build, playback, caption, offer, reversible }: Header, rev: number, state: Position) {
  return { formatVersion, rev, base, build, playback, caption, offer, reversible, state }
}

function engineDigest(state: Position) {
  return state.engine === undefined ? undefined : digest(stableJSON(state.engine))
}

function boardJSON(header: Header, rev: number, state: Position, engineHash?: string, encode = stableJSON) {
  return encode({ ...record(header, rev, boardState(state)), engineHash })
}

function legacyHash(header: Header, rev: number, state: Position) {
  return digest(stableJSON(record(header, rev, state)))
}

// Recovery verifies both the materialized engine and its binding to the
// board, all audience masks, move, revision, parent and original build.
export function verifyPosition({ rev, state, formatVersion }: ArchivePosition, saved: Omit<Archived, 'delta' | 'engineDelta'>) {
  check(formatVersion === saved.formatVersion, broken)
  if (formatVersion === 3) check(legacyHash(saved, rev, state) === saved.hash, broken)
  else {
    check(engineDigest(state) === saved.engineHash, broken)
    check(digest(boardJSON(saved, rev, state, saved.engineHash)) === saved.hash, broken)
  }
}

export function boardVerifier() {
  const legacy = legacyPositionJSON()
  const encode = jsonEncoder({ immutable: true })
  return (saved: Archived, { rev, state, formatVersion }: ArchivePosition) => {
    check(formatVersion === saved.formatVersion, broken)
    const json = formatVersion === 3 ? legacy(record(saved, rev, state))
      : boardJSON(saved, rev, state, saved.engineHash, encode)
    check(digest(json) === saved.hash, broken)
    return json.length
  }
}

export function encodePosition(header: Header, rev: number, state: Position, previous?: ArchivePosition) {
  check(header.base === previous?.rev, broken)
  if (header.formatVersion === 3) {
    const hash = legacyHash(header, rev, state)
    return Buffer.concat([Buffer.from([0x54, 0x37, 3]), deflate({ ...header, hash, delta: stateDelta(previous?.state, state) })])
  }
  const engineHash = engineDigest(state)
  const hash = digest(boardJSON(header, rev, state, engineHash))
  const delta = stateDelta(previous && boardState(previous.state), boardState(state))
  const board = deflate({ ...header, engineDelta: undefined, engineHash, hash, delta })
  const prefix = Buffer.from([0x54, 0x37, 4, 0, 0, 0, 0])
  prefix.writeUInt32BE(board.length, 3)
  const parts = [prefix, board]
  if (engineHash) parts.push(deflate(stateDelta(previous?.state.engine, state.engine)))
  return Buffer.concat(parts)
}

function expand(saved: Archived, rev: number, previous: ArchivePosition | undefined, engine: boolean): ArchivePosition {
  const { formatVersion } = saved
  check(rev === 0 ? saved.base === undefined && !previous :
    previous && previous.formatVersion === formatVersion && previous.rev === saved.base && previous.rev < rev, broken)
  const parent = previous?.state
  let state = applyStateDelta<Position>(formatVersion === 4 && parent?.engine ? boardState(parent) : parent, saved.delta)
  if (formatVersion === 4) {
    check(!Object.hasOwn(state, 'engine') && !(state.playbackOnly && saved.engineHash), broken)
    if (engine && saved.engineHash) {
      check(saved.engineDelta !== undefined, broken)
      state = { ...state, engine: applyStateDelta<EngineImage>(parent?.engine, saved.engineDelta) }
      check(state.engine, broken)
    }
  }
  check(state.facts && (!rev || !state.engine || parent?.engine), broken)
  check(state.playbackOnly === undefined || (state.playbackOnly === true && !state.engine), broken)
  return { formatVersion, rev, state }
}

export function expandPosition(saved: Archived, rev: number, previous?: ArchivePosition) {
  return expand(saved, rev, previous, true)
}

export function readBoardPosition(bytes: Uint8Array, rev: number, previous?: ArchivePosition) {
  const saved = decode(bytes, false)
  return { saved, position: expand(saved, rev, previous, false) }
}
