import { Match as Game } from '../engine.ts'
import { reprojectDecision, type Position } from '../engine/effects.ts'
import { checkPlayable } from '../engine/interruption.ts'
import type { Allocation } from '../engine/payments.ts'
import type { Piece } from '../engine/api.ts'
import { restoreEngine } from './engineState.ts'
import { validateBoundary } from './obligations.ts'
import { decode, expandArchive, isStored, offerFingerprint, readStored, type unpack, type Archived, type ArchiveBase } from './boardStorage.ts'
export { decode, unpack } from './boardStorage.ts'
import type { PlaybackMove } from '../engine/playbackMove.ts'
import type { ReplayInput } from '../engine/replay.ts'
import { scenarioFor } from '../story/index.ts'
import { findPuzzle } from '../puzzles/index.ts'
import type { Side, Frame } from '../types.ts'
import { releaseNumber, version } from '../version.ts'
import type { Match } from './model.ts'
import { check, Invalid } from './validation.ts'

export type Step = { rev: number; parent: number; side: Side; key: string | null; frame: Uint8Array }
export type FrameRow = Pick<Step, 'rev' | 'frame'>
export type Move = { labelMessage?: import('../engine/messages.ts').Message; key: string; input: ReplayInput; parentDigest?: string }
export type Recording = { caption?: import('../engine/messages.ts').Message; playback?: PlaybackMove; frame: Frame; menu?: string[]; digest?: string; build?: string }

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

export function deal(m: Match) {
  const puzzle = m.puzzle ? findPuzzle(m.puzzle) : undefined
  check(!m.puzzle || puzzle, 'This puzzle is no longer available.')
  const scenario = m.heist ? { setup: m.setup!, heist: m.heist } : scenarioFor(m)
  const corp = m.seats.corp.deck!, runner = m.seats.runner.deck!
  // Rooms validate both decks against the announced format. A solo or
  // prepared opponent's deck label need not describe a public restriction.
  const format = m.room && corp.format === runner.format ? corp.format : undefined
  return new Game(m.seed, corp, runner, scenario, puzzle, !!m.room && m.spectators, format)
}

export class IncompatibleHeist extends Invalid {
  constructor(rev: number) {
    super('This heist used earlier rules and cannot resume at revision ' + rev + '. To end it, open Match or Menu and choose Concede.')
  }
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

export function restorePosition(base: ArchiveBase, m: Match): Game {
  if (!base.state.engine) throw Error('Missing playable state')
  return restoreEngine(base.state.engine, base.boards, m)
}

// Rewind targets and the live head must both project a complete legal
// offer. A different build may issue fresh keys, even on an ancestor.
export function restoreOffer(base: ArchiveBase, m: Match, stored: Archived) {
  const game = restorePosition(base, m)
  checkPlayable(game)
  if (stored.offer !== offerFingerprint(game.project(game.actingSeat, false, !!m.room), game.menu())) {
    check(stored.build !== version)
    game.reissueMenu(version)
  }
  return game
}

type RestoreOptions = {
  checkpoint?: Game
  base?: ArchiveBase
  remember?: (game: Game, base: ArchiveBase) => void
  verifyAll?: boolean
  rulesRelease?: number
}

export async function restoreGame(
  m: Match,
  path: Omit<Step, 'frame'>[],
  load: (revisions: number[]) => Promise<Map<number, FrameRow>>,
  { checkpoint, base, remember, verifyAll = false, rulesRelease = releaseNumber }: RestoreOptions = {},
) {
  // A previous replica might reproduce the entire branch but then
  // apply a different rule to the next click during a rolling update.
  const older = m.version !== version
  check(!older || (m.rulesRelease ?? 0) <= rulesRelease,
    'This match uses a newer game release. Reconnect after the rollout to continue.')
  const failure = older
    ? 'This match used earlier rules and cannot resume. Start a new match or rewind to an earlier decision.'
    : 'Could not reproduce this save. The recorded match was preserved.'
  const mismatch = (rev: number) => older && m.heist
    ? new IncompatibleHeist(rev) : new Invalid(failure + ' First mismatch at revision ' + rev + '.')
  check((checkpoint !== undefined || path[0]?.rev === 0) && path.at(-1)?.rev === m.head, failure)
  // A v3 suffix needs no historical rules, menus, input keys or deal.
  // Fold immutable records into the cached parent, then open just the
  // pending prompt. A failed or foreign position never becomes a live game.
  const head = (await load([m.head])).get(m.head)
  check(head, failure)
  if (isStored(head.frame)) {
    const rows = path.length > 1 ? await load(path.slice(0, -1).map(d => d.rev)) : undefined
    let stored: ReturnType<typeof readStored> | undefined
    for (const d of path) {
      try {
        const row = d.rev === m.head ? head : rows?.get(d.rev)
        check(row && d.parent === (base?.rev ?? -1))
        const saved = readStored(row.frame)
        base = expandArchive(saved, d.rev, base)
        if (d.rev === m.head) stored = saved
        else if (verifyAll) restoreOffer(base, m, saved)
      } catch { throw mismatch(d.rev) }
    }
    try {
      check(base && base.rev === m.head && stored)
      // The destination verifies its hash when its boards are materialized.
      const game = restoreOffer(base, m, stored)
      remember?.(game, base)
      return game
    } catch { throw mismatch(m.head) }
  }
  // Temporary pre-v3 reader. Legacy matches keep their writer until the
  // one-time migration can verify and convert the entire branch atomically.
  let game: Game
  try {
    game = checkpoint ?? deal(m)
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
  } catch { throw mismatch(m.head) }
  return game
}
