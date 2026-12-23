// Offline maintenance helper. Run in the TypeScript checkout that owns
// the source recording. Inputs and candidate frames contain private data.
// This module has no database, filesystem, network or command-line code.
import { createHash } from 'node:crypto'
import { isDeepStrictEqual as same } from 'node:util'
import { lastUnversionedPool } from '../../engine/poolVersion.ts'
import { captureEngine } from '../../engine/restore/engineState.ts'
import {
  encodePosition, expandArchive, offerFingerprint, readStored, verifyPosition,
  type ArchiveBase, type Archived,
} from '../../server/boardStorage.ts'
import type { Match } from '../../server/model.ts'
import { restoreOffer, restorePosition, type Step } from '../../server/recording.ts'

export type VerifiedHead = {
  /** Verified independently of the frame rewrite. Null means keep the existing pin. */
  metadata: { cardPoolVersion: 1 } | null
  /** All rows in branch order. Unchanged rows reuse the original bytes. */
  candidates: Step[]
  changed: number
  checked: number
  /** Effective engine timing at the recorded head, excluding deferred upgrades. */
  timing: { before: number; after: number; upgraded: boolean }
}

const timingFlags = ['combinedMovement', 'openWindowOptions', 'turnWindowOptions', 'publicQuestions']

function envelope({ hash: _hash, delta: _delta, ...header }: Archived) {
  return header
}

// Only add literal defaults consumed by loadPosition and restoreBoard.
// A restore/capture round trip would drop fields unknown to this reader.
// Never mutate a root shared with the original parent or a sibling fork.
function withTiming(state: ArchiveBase['state'], upgrade: boolean) {
  const engine = state.engine!
  const root = engine.root
  if (!upgrade && (Object.hasOwn(root, 'timingVersion') || timingFlags.some(k => Object.hasOwn(root, k)))) return state
  return { ...state, engine: { ...engine, root: { ...root, timingVersion: upgrade ? 11 : 0 } } }
}

function decision(game: ReturnType<typeof restorePosition>, base: ArchiveBase, room: boolean) {
  const menu = game.menu()
  const frame = game.frame(room)
  return {
    image: captureEngine(game, base.boards),
    frame, menu, fingerprint: offerFingerprint(frame[game.actingSeat], menu),
    keys: menu.map((_, i) => game.wireKey(i)),
    actor: game.actingSeat, number: game.decisionNumber,
    legacy: game.legacyChoices, reissued: game.reissuedMenu,
    timing: game.timingVersion, prepared: game.preparedSide,
  }
}

// Compare the recorded rules state separately from the menu that would be
// offered on resume. No production signing key is needed or read. Both lanes
// use the same built-in offline key and compare every semantic menu term.
function restore(m: Match, base: ArchiveBase, saved: Archived, tryRefresh = false) {
  const room = !!m.room
  const raw = restorePosition(base, m)
  const before = raw.timingVersion
  // Let the original engine alone decide whether this menu is uncommitted.
  // The second, independent restoreOffer below must agree with the refresh.
  if (tryRefresh && before === 10 && !m.pendingTiming) raw.refreshCardOffer()
  const recorded = decision(raw, base, room)
  const head = m.head === base.rev
  const target = { ...m, pendingTiming: structuredClone(m.pendingTiming) }
  // Like matchStore.rewind, restore the offer before discarding a later
  // pending preference. Never apply the head's settings to an ancestor.
  if (!head) {
    target.head = base.rev
    target.revision++
    target.branch++
  }
  const game = restoreOffer(base, target, saved)
  if (target.pendingTiming) game.refreshLegacyPreparation(target.pendingTiming)
  const upgrade = game.resumeTiming()
  const offered = decision(game, base, room)
  const pending = head ? target.pendingTiming : undefined
  if (pending) game.applyTiming(pending)
  const next = head ? m.nextAction : undefined
  const queued = next && game.afterClickPass(next.side, next.quote, next.plan)
  return {
    before,
    result: { recorded, offered, upgrade, pending, queued, afterTiming: pending && decision(game, base, room) },
  }
}

/**
 * Pin a pre-wire game only in its match header. Check every affected
 * rewind position under both headers, preserving its exact frame bytes.
 * Refresh a head only if TypeScript would do so on ordinary resume.
 */
export function verifyHead(m: Match, line: Step[]): VerifiedHead {
  let reason = 'invalid-line'
  try {
    if (!line.length || line.at(-1)?.rev !== m.head || m.winner || m.playbackOnly || m.replayExpired ||
        !Number.isSafeInteger(m.revision) || m.revision < m.head ||
        !Number.isSafeInteger(m.branch) || m.branch < 0 || !m.id || !m.seed) throw Error()
    const unpinned = !Object.hasOwn(m, 'cardPoolVersion')
    const pool = unpinned ? lastUnversionedPool : m.cardPoolVersion
    reason = 'invalid-pool'
    if (lastUnversionedPool !== 1 || !pool || !Number.isSafeInteger(pool) || pool < 1) throw Error()
    const metadata = unpinned ? { cardPoolVersion: 1 as const } : null
    const pinned = metadata ? { ...m, ...metadata } : m
    let original: ArchiveBase | undefined
    const candidates: Step[] = []
    let changed = 0
    let timing: VerifiedHead['timing'] | undefined
    for (const row of line) {
      const { rev, parent } = row
      reason = 'invalid-chain'
      if (!Number.isSafeInteger(rev) || parent !== (original?.rev ?? -1) ||
          (original ? rev <= parent : rev !== 0)) throw Error()
      reason = 'invalid-envelope'
      const saved = readStored(row.frame)
      const requires = Reflect.get(saved, 'requires')
      if (requires !== undefined && (!Array.isArray(requires) || requires.length)) throw Error()
      if (saved.playback.kind === 'opening' ? rev !== 0 || row.side != null
        : !rev || saved.playback.actor !== row.side) throw Error()
      reason = 'source-checksum'
      const before = expandArchive(saved, rev, original)
      verifyPosition(before, saved)
      reason = 'not-playable'
      if (!before.state.engine || before.state.playbackOnly || before.boards.corp.winner || before.boards.runner.winner) throw Error()
      reason = 'conflicting-pool'
      const root = before.state.engine.root
      if (Object.hasOwn(root, 'cardPoolVersion') && (unpinned || root.cardPoolVersion !== pool)) throw Error()
      if (rev !== m.head) {
        if (metadata) {
          reason = 'ancestor-restore'
          if (!same(restore(m, before, saved), restore(pinned, before, saved))) throw Error()
        }
        candidates.push(row)
        original = before
        continue
      }

      reason = 'source-restore'
      const baseline = restore(m, before, saved, true)
      if (metadata) {
        reason = 'metadata-restore'
        if (!same(baseline, restore(pinned, before, saved, true))) throw Error()
      }
      const current = baseline.result.recorded.timing
      const upgraded = current !== baseline.before
      reason = 'unsafe-refresh'
      if (upgraded && (baseline.before !== 10 || current !== 11 ||
          baseline.result.offered.timing !== current)) throw Error()
      timing = { before: baseline.before, after: current, upgraded }
      reason = 'candidate-checksum'
      const state = withTiming(before.state, upgraded)
      const bytes = state !== before.state
        ? encodePosition(envelope(saved), rev, state, original) : row.frame
      const encoded = readStored(bytes)
      const after = expandArchive(encoded, rev, original)
      verifyPosition(after, encoded)
      reason = 'changed-record'
      if (!same(envelope(saved), envelope(encoded)) || !same(state, after.state) || !same(before.boards, after.boards)) throw Error()

      reason = 'candidate-restore'
      if (!same(baseline.result, restore(m, after, encoded).result)) throw Error()
      if (metadata && !same(baseline.result, restore(pinned, after, encoded).result)) throw Error()
      if (same(saved, encoded)) candidates.push(row)
      else {
        changed++
        candidates.push({ ...row, frame: bytes })
      }
    }
    if (!timing) throw Error()
    return { metadata, candidates, changed, checked: line.length, timing }
  } catch {
    throw new Error(reason)
  }
}

function digest(bytes: string | Uint8Array) {
  return createHash('sha256').update(bytes).digest('hex')
}

/** Private COPY payload for normalize.sql. Use the original SQL text to
 * bind the proposal to the exact match, including its concurrent settings. */
export function proposal(data: string, line: Step[]): string | undefined {
  let m: Match
  try { m = JSON.parse(data) } catch { throw Error('invalid-header') }
  if (!m || typeof m.id !== 'string' || typeof m.seed !== 'string') throw Error('invalid-header')
  if (m.winner || m.pendingTiming || m.nextAction || m.rewind || m.playbackOnly) return
  const epoch = m.recordingEpoch ?? 0
  if (!Number.isSafeInteger(epoch) || epoch < 0) throw Error('invalid-epoch')
  const { metadata, candidates, timing, changed } = verifyHead(m, line)
  if (!metadata && !changed) return
  if (changed && !(timing.upgraded || (timing.before === 0 && timing.after === 0))) throw Error('unsupported-timing')
  const path = line.map(r => `${r.rev}:${r.parent}:${r.side ?? ''}:${digest(r.frame)}\n`).join('')
  const bytes = candidates.at(-1)!.frame
  return [
    digest(m.id), digest(data), m.head, m.revision, m.branch, epoch, metadata ? 't' : 'f',
    digest(path), digest(line.at(-1)!.frame), digest(bytes),
    changed ? Buffer.from(bytes).toString('hex') : '-', timing.before, timing.after,
  ].join('|')
}
