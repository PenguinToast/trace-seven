import { deflateSync, inflateSync } from 'node:zlib'
import { Match as Game } from '../engine.ts'
import type { ReplayInput } from '../engine/replay.ts'
import { scenarioFor } from '../story/index.ts'
import { findPuzzle } from '../puzzles/index.ts'
import type { Side, Frame } from '../types.ts'
import { releaseNumber, version } from '../version.ts'
import { legacyMatches } from './legacyRecording.ts'
import type { Match } from './model.ts'
import { check, Invalid } from './validation.ts'

export type Step = { rev: number; parent: number; side: Side; key: string; frame: Uint8Array }
export type Move = { key: string; input: ReplayInput; parentDigest?: string }
type Recording = { frame: Frame; menu?: string[]; digest?: string; build?: string }

// Keep engine metadata outside the views. The small move, stored
// in steps.key, lets a restart under the same rules skip inflating older frames.
export function encode(frame: Frame, menu: string[], digest?: string, build = version) {
  return deflateSync(JSON.stringify({ frame, menu, digest, build }), { level: 6 })
}
export function decode(s: Step): Recording {
  const value = JSON.parse(inflateSync(s.frame).toString())
  return 'frame' in value ? value : { frame: value }
}
export function moveFrom(key: string): { key: string; input?: ReplayInput; parentDigest?: string } {
  check(typeof key === 'string', 'Missing saved decision')
  if (!key.startsWith('{')) return { key }
  const move = JSON.parse(key)
  check(typeof move.key === 'string' && move.input, 'Invalid saved decision')
  return move
}

export function deal(m: Match) {
  const puzzle = m.puzzle ? findPuzzle(m.puzzle) : undefined
  check(!m.puzzle || puzzle, 'This puzzle is no longer available.')
  const scenario = m.heist ? { setup: m.setup!, heist: m.heist } : scenarioFor(m)
  return new Game(m.seed, m.seats.corp.deck!, m.seats.runner.deck!, scenario, puzzle, !!m.room && m.spectators)
}

export class IncompatibleHeist extends Invalid {
  constructor(rev: number) {
    super('This heist used earlier rules and cannot resume at revision ' + rev + '. To end it, open Match or Menu and choose Concede.')
  }
}

// A rewind or an off-turn setting can change the match version without
// replacing this board. Only its producing build can establish that an
// offer is old. Format 1 predates the per-board stamp.
export function restoreOffer(game: Game, { frame, digest, build, menu }: Recording) {
  if (!menu) return
  const seat = game.actingSeat
  const saved = frame[seat]
  check(frame.corp.decision === seat && saved.decision === seat &&
    Array.isArray(menu) && saved.actions.length === menu.length &&
    new Set(menu).size === menu.length && menu.every(id => typeof id === 'string') &&
    saved.actions.every((a, j) => a.key === game.wireKey(j)))

  const canReissue = digest !== undefined &&
    (build === undefined ? digest.startsWith('1:') : typeof build === 'string' && build !== version)
  const available = new Set(game.menu())
  if (menu.length === available.size && menu.every(id => available.has(id))) {
    game.restoreMenu(menu)
    if (!canReissue) return
    // A cost or target in the question can change even when all of
    // the answers retain their semantic IDs.
    const current = game.project(seat, false)
    if (saved.prompt === current.prompt && JSON.stringify(saved.actions) === JSON.stringify(current.actions)) return
  }
  check(canReissue)
  game.reissueMenu(version)
}

type RestoreOptions = { checkpoint?: Game; verifyAll?: boolean; rulesRelease?: number }

export async function restoreGame(
  m: Match,
  path: Omit<Step, 'frame'>[],
  load: (revisions: number[]) => Promise<Map<number, Step>>,
  { checkpoint, verifyAll = false, rulesRelease = releaseNumber }: RestoreOptions = {},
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
  // The first board is the opening deal or the verified in-memory
  // checkpoint. Its input has already been applied.
  const moves = path.slice(1).map(d => {
    try { return moveFrom(d.key) }
    catch { throw mismatch(d.rev) }
  })

  // Verify every active ancestor when rules change. For positional saves,
  // even one unchecked menu could silently turn the next key into another play.
  verifyAll ||= older || moves.some((move) => !move.input)
  let game: Game
  try {
    game = checkpoint ?? deal(m)
  } catch {
    throw mismatch(path[0].rev)
  }
  for (let i = 0; i < path.length; i += 128) {
    const batch = path.slice(i, i + 128)
    // A semantic move carries the digest of the position it was made
    // from. Only legacy ancestors and the head need their original views.
    const required = batch.filter((d, offset) =>
      d.rev === m.head || (verifyAll && moves[i + offset].parentDigest === undefined))
    const tape = required.length ? await load(required.map(d => d.rev)) : undefined
    for (const [offset, d] of batch.entries()) {
      const pos = i + offset
      if (pos) {
        const { key, input } = moves[pos - 1]
        try {
          if (input) game.resume(d.side, input)
          else game.apply(d.side, key)
        } catch {
          throw mismatch(d.rev)
        }
      }
      const last = d.rev === m.head
      if (!verifyAll && !last) continue
      const parentDigest = moves[pos]?.parentDigest
      if (!last && parentDigest !== undefined) {
        if (!game.matchesDigest(parentDigest)) throw mismatch(d.rev)
        continue
      }
      const step = tape?.get(d.rev)
      if (!step) throw mismatch(d.rev)
      const recorded = decode(step)
      const positional = last ? !recorded.menu : !moves[pos].input
      if (recorded.digest !== undefined && (!recorded.menu || !game.matchesDigest(recorded.digest)))
        throw mismatch(d.rev)
      if ((recorded.digest === undefined || positional) &&
          !legacyMatches(game.frame(), recorded.frame, positional, m.spectators)) throw mismatch(d.rev)
      if (last) {
        try {
          restoreOffer(game, recorded)
        } catch {
          throw mismatch(d.rev)
        }
      }
    }
  }
  return game
}
