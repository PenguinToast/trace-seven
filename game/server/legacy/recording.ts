// Temporary pre-v3 reader. Keep historical order, recorded inputs and
// recovery digests together until the last legacy match has been converted.
import type { Match as Game } from '../../engine.ts'
import type { Piece } from '../../engine/api.ts'
import { reprojectDecision, type Position } from '../../engine/effects.ts'
import { checkPlayable } from '../../engine/interruption.ts'
import type { Allocation } from '../../engine/payments.ts'
import type { Frame } from '../../types.ts'
import { version } from '../../version.ts'
import { decode, offerFingerprint, type unpack } from '../boardStorage.ts'
import { validateBoundary } from '../obligations.ts'
import type { FrameRow, Move, Recording, Step } from '../recording.ts'
import { check } from '../validation.ts'

// Bare recordings from before semantic choices could never be resumed.
// A partly damaged private envelope must fail, even on a finished branch.
export function legacyPlaybackOnly(source: ReturnType<typeof unpack>) {
  return source.formatVersion === undefined && source.digest === undefined && source.menu === undefined
}

export function moveFrom(key: string | null): Move {
  check(typeof key === 'string', 'Missing saved decision')
  const move = JSON.parse(key)
  check(typeof move?.key === 'string' && move.input, 'Invalid saved decision')
  return move
}

// Bind the actual copies in the v2 source order before checking the digest
// or resuming a child. Never create or drop a source.
function orderedSources({ choice }: Position) {
  return choice.choose === 'funding-source' || choice.choose === 'prevent-damage'
}

function sourceKey(source: Piece | 'pool' | 'run') {
  return typeof source === 'string' ? source : 'card/' + source.uid
}

function reorder<T extends Piece | 'pool' | 'run'>(pieces: T[], keys: string[]) {
  check(pieces.length === keys.length)
  const available = new Map(pieces.map(p => [sourceKey(p), p]))
  const ordered = keys.map(key => {
    const source = available.get(key)
    check(source)
    available.delete(key)
    return source
  })
  if (ordered.every((p, i) => p === pieces[i])) return false
  pieces.splice(0, pieces.length, ...ordered)
  return true
}

export function restoreLegacyOrder(game: Game, frame: Frame) {
  if (game.winner) return
  const position = game.decisionState()
  if (!orderedSources(position)) return
  const view = frame[game.actingSeat]
  if (position.choice.choose === 'funding-source') {
    const { payment, assigned, remaining } = position.selection as Allocation
    const funding = view.funding
    check(funding && payment.side === game.actingSeat && funding.cost === payment.amount)
    const keys = funding.sources.map(({ kind, uid, assigned: used }, i) => {
      const key = kind === 'card' ? 'card/' + uid : kind
      const paid = assigned[i]
      check(used === paid?.used && (!paid || key === sourceKey(paid.source)))
      return key
    })
    if (!reorder(remaining, keys.slice(assigned.length))) return
  } else {
    const { offered } = position.selection as { offered: Piece[] }
    if (!reorder(offered, view.actions.map(a => 'card/' + a.card))) return
  }
  Object.assign(game, { current: reprojectDecision(position) })
}

export function checkLegacyOffer(game: Game, record: Recording): asserts record is Recording & { menu: string[]; build: string } {
  const { frame, build, menu } = record
  check(menu && typeof build === 'string' && build.length)
  const seat = game.actingSeat
  const saved = frame[seat]
  check(frame.corp.decision === seat && saved.decision === seat &&
    Array.isArray(menu) && saved.actions.length === menu.length &&
    new Set(menu).size === menu.length && menu.every(id => typeof id === 'string') &&
    saved.actions.every((a, j) => a.key === game.wireKey(j)))
}

// A rewind or an off-turn setting can change the match version without
// replacing this board. Only its producing build can establish that an
// offer is old.
function restoreLegacyOffer(game: Game, record: Recording) {
  checkLegacyOffer(game, record)
  const { frame, build, menu } = record
  const seat = game.actingSeat
  const saved = frame[seat]
  const canReissue = build !== version
  const available = new Set(game.menu())
  if (menu.length === available.size && menu.every(id => available.has(id))) {
    game.restoreMenu(menu)
    if (!canReissue) return
    // A cost or target in the question can change even when all of
    // the answers retain their semantic IDs.
    const current = game.project(seat, false)
    if (offerFingerprint(saved, menu) === offerFingerprint(current, menu)) return
  }
  check(canReissue)
  game.reissueMenu(version)
}

export async function restoreLegacyGame(
  path: Omit<Step, 'frame'>[],
  head: FrameRow,
  load: (revisions: number[]) => Promise<Map<number, FrameRow>>,
  { checkpoint, deal, older, verifyAll, mismatch }: {
    checkpoint?: Game
    deal: () => Game
    older: boolean
    verifyAll: boolean
    mismatch: (rev: number) => Error
  },
) {
  let game: Game
  try {
    game = checkpoint ?? deal()
  } catch {
    throw mismatch(path[0].rev)
  }
  const prior = verifyAll ? await load(path.slice(0, -1).map(d => d.rev)) : undefined
  // A warm engine receives just the missing moves. A cold path includes
  // the opening deal, already applied by deal() above.
  for (let i = checkpoint ? 0 : 1; i < path.length; i++) {
    const d = path[i]
    let move: Move
    try {
      move = moveFrom(d.key)
      check(typeof move.parentDigest === 'string')
    } catch {
      throw mismatch(d.rev)
    }
    try {
      // A warm checkpoint already owns its source order. On a cold path
      // the full preflight has the rows, and ordinary recovery only needs
      // an intermediate frame for a pending funding or prevention question.
      const position = game.decisionState()
      let saved: Recording | undefined
      if (prior || i > 0 && orderedSources(position)) {
        const row = (prior ?? await load([d.parent])).get(d.parent)
        check(row)
        saved = decode(row)
        restoreLegacyOrder(game, saved.frame)
      }
      // A matching digest and menu alone cannot prove the parent still
      // owns the unpaid cost or unfinished effect.
      checkPlayable(game)
      validateBoundary(game, position)
      if (prior || older) check(game.matchesRecoveryDigest(move.parentDigest))
      if (prior) {
        check(saved && (saved.digest === move.parentDigest || game.matchesRecoveryDigest(saved.digest)))
        restoreLegacyOffer(game, saved)
      }
    } catch { throw mismatch(d.parent) }
    try {
      game.resume(d.side, move.input)
    } catch {
      throw mismatch(d.rev)
    }
  }
  try {
    const saved = decode(head)
    restoreLegacyOrder(game, saved.frame)
    if (!game.winner) {
      checkPlayable(game)
      validateBoundary(game, game.decisionState())
    }
    check(game.matchesRecoveryDigest(saved.digest))
    restoreLegacyOffer(game, saved)
  } catch { throw mismatch(head.rev) }
  return game
}
