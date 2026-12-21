import type { Client } from 'pg'
import { compactTape } from '../engine/recordedMessages.ts'
import { compactReplayVersion, playbackVersion, replayExpired, type CompactTape, type PlaybackTape, type Tape } from '../protocol.ts'
import type { Side } from '../types.ts'
import { adminDirectory } from './adminDirectory.ts'
import { adminReplay } from './adminPlayback.ts'
import type { Operation, PlayerConnection } from './commands.ts'
import type { LegacyBookmark } from './history.ts'
import type { MatchStore } from './matchStore.ts'
import { isSolo, rewindRestriction, savedScorecards, seat, type Match } from './model.ts'
import { recoverTotals, type Backfill } from './scorecards.ts'
import { playerCard } from './playerCard.ts'
import { linkedPerspective } from './replayLinks.ts'
import { permitsViewing } from './spectator.ts'
import { annotateCommand } from './tracing.ts'
import { check, identifier, plain, type Fields } from './validation.ts'

// The transport and the reader use the same allowlist. Neither the wire
// payload nor the calling thread can opt out of the administrator check.
const recording = { cost: 20, permission: 'guest' } as const
const admin = { cost: 20, permission: 'admin' } as const
export const archiveOperations = {
  playerCard: { cost: 5, permission: 'account' }, previewPlayerCard: { cost: 5, permission: 'account' },
  visitPlayerCard: { cost: 10, permission: 'guest' },
  log: { ...recording, cost: 1 }, history: recording, matchTotals: recording, replay: recording, linkedReplay: recording,
  spectatorLog: { cost: 20, permission: 'account' },
  adminDirectory: { ...admin, cost: 5 }, adminLog: admin, adminReplay: admin,
} as const
export type ArchiveOperation = keyof typeof archiveOperations
export function isArchiveOperation(op: unknown): op is ArchiveOperation {
  return typeof op === 'string' && Object.hasOwn(archiveOperations, op)
}
export function archivePolicy(op: ArchiveOperation, guest: boolean) {
  const { cost, permission } = archiveOperations[op]
  check(!guest || permission === 'guest', 'Sign in to use this feature.')
  return { op, access: 'read', archive: true, lobby: false, cost, admin: permission === 'admin' } as const
}

type ArchiveStore = Pick<MatchStore, 'archive' | 'get' | 'logPage' | 'matchLog' | 'history' | 'replay' | 'playback'>
export type ArchiveConnection = Pick<PlayerConnection, 'owner' | 'user' | 'following' | 'adminWatch'>
export type ArchiveReply = { value?: unknown; gzipReplay?: Tape | CompactTape | PlaybackTape; bookmark?: number }

function legacyBookmark(p: Fields): LegacyBookmark | undefined {
  if (p.formatVersion !== playbackVersion || p.legacyMove === undefined) return
  check(typeof p.legacyMove === 'number' && Number.isSafeInteger(p.legacyMove) && p.legacyMove >= 0)
  return { move: p.legacyMove }
}

// Negotiate after choosing the viewer's perspective. Older clients expect
// expanded captions in both plain and compressed replies.
export function replayReply(tape: Tape | PlaybackTape, p: Fields, bookmark?: LegacyBookmark): ArchiveReply {
  const value = tape.formatVersion === playbackVersion ? tape :
    p.formatVersion === compactReplayVersion ? compactTape(tape) : tape
  const reply: ArchiveReply = p.compression === 'gzip' ? { gzipReplay: value } : { value }
  if (bookmark) reply.bookmark = bookmark.step
  return reply
}

async function logReply(store: ArchiveStore, m: Match, side: Side | 'spectator' | 'omni', p: Fields) {
  check(p.branch === m.branch, 'The match was rewound. Reopen the log.', 'stale_log')
  const { revision } = p
  check(typeof revision === 'number' && Number.isSafeInteger(revision) && revision >= 0 && revision <= m.revision)
  if (p.details === true) {
    const { after } = p
    check(after === undefined || (typeof after === 'number' && Number.isSafeInteger(after) && after >= -1 && after < revision))
    return { value: await store.logPage(m, side, revision, after) }
  }
  return { value: await store.matchLog(m, side, revision, p.structured === true) }
}

// Live commands and archive reads share the same guest and retention rules.
export async function commandMatch(store: Pick<ArchiveStore, 'get'>, op: Operation, p: Fields, { owner, user }: ArchiveConnection) {
  check(identifier(p.match))
  const m = await store.get('matches', p.match, undefined, owner)
  const side = seat(m, owner)
  check(user || op === 'linkedReplay' || (side && isSolo(m)), 'Table unavailable', 'table_unavailable')
  // Deny all board, log, sharing and recovery paths at the deadline,
  // independently of the background purge or any cached frames.
  check(!replayExpired(m), side ? 'The recording expired. The result is still in Match history.' : 'Table unavailable', 'expired')
  return { m, side }
}

export function checkSpectator(m: Match, side: Side | undefined) {
  check(m.room && m.spectators === true, 'Table unavailable')
  check(!side, 'You have a seat at this table. Select Resume to play.')
}

// The caller checks session and admin membership inside the read transaction.
// Only socket-owned grants enter this reader. The payload cannot create one.
export async function handleArchiveCommand(
  db: Client, store: ArchiveStore, op: ArchiveOperation, p: Fields, connection: ArchiveConnection,
): Promise<ArchiveReply & { backfill?: Backfill }> {
  check(p.name === undefined || plain(p.name, 24))
  if (op === 'playerCard' || op === 'previewPlayerCard' || op === 'visitPlayerCard') {
    check(connection.user || op === 'visitPlayerCard', 'Sign in to use this feature.')
    return { value: await playerCard(db, store.archive, op, connection.owner, p) }
  }
  if (op === 'adminDirectory') return { value: await adminDirectory(db, p) }
  if (op === 'adminReplay') {
    const bookmark = legacyBookmark(p)
    const tape = p.formatVersion === playbackVersion ? await adminReplay(db, p, true, bookmark) : await adminReplay(db, p)
    return replayReply(tape, p, bookmark)
  }
  const { m, side } = await commandMatch(store, op, p, connection)
  if (op === 'adminLog') {
    check(connection.adminWatch?.match === m.id, 'Open the live board first')
    return logReply(store, m, 'omni', p)
  }
  if (op === 'spectatorLog') {
    checkSpectator(m, side)
    const s = connection.following
    check(s && permitsViewing(m, s) && s.perspective === p.perspective, 'Open the live board first')
    return logReply(store, m, s.perspective === 'public' ? 'spectator' : s.perspective, p)
  }
  if (op === 'linkedReplay') {
    const grant = linkedPerspective(m, p.key, connection.user)
    return replay(grant.side, grant.perspective)
  }
  check(side, 'Table unavailable')
  if (op === 'log') return logReply(store, m, side, p)
  if (op === 'history') {
    const block = rewindRestriction(m)
    check(!block, block)
    return { value: await store.history(m, side) }
  }
  if (op === 'matchTotals') {
    check(m.winner && p.branch === m.branch, 'The replay changed. Open the match again.')
    const saved = savedScorecards(m)
    if (saved) return { value: saved[side] }
    const backfill = await recoverTotals(db, m.id)
    check(backfill, 'Table unavailable')
    return { value: backfill.scorecards[side], backfill }
  }
  check(op === 'replay', 'Unknown request')
  check(p.perspective === 'omni' || p.perspective === 'corp' || p.perspective === 'runner')
  return replay(side, p.perspective)

  async function replay(viewer: Side, perspective: Side | 'omni') {
    const bookmark = legacyBookmark(p)
    const scorecard = op === 'replay' && p.formatVersion === playbackVersion && p.stats === true
    if (op === 'replay') annotateCommand({ scorecard: scorecard ? 1 : 0 })
    const tape = p.formatVersion === playbackVersion
      ? await store.playback(m, viewer, perspective, bookmark, scorecard)
      : await store.replay(m, viewer, perspective)
    return replayReply(tape, p, bookmark)
  }
}
