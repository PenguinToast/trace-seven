import { deflateSync, inflateSync } from 'node:zlib'
import { Match as Game } from '../engine.ts'
import type { ReplayInput } from '../engine/replay.ts'
import { scenarioFor } from '../story/index.ts'
import { findPuzzle } from '../puzzles/index.ts'
import type { Side, Frame } from '../types.ts'
import { version } from '../version.ts'
import { legacyMatches } from './legacyRecording.ts'
import type { Match } from './model.ts'
import { check, Invalid } from './validation.ts'

export type Step = { rev: number; parent: number; side: Side; key: string; frame: Uint8Array }
export type Move = { key: string; input: ReplayInput; parentDigest?: string }
type Recording = { frame: Frame; menu?: string[]; digest?: string }

// Keep engine metadata outside the views. The small move, stored
// in steps.key, lets a restart under the same rules skip inflating older frames.
export function encode(frame: Frame, menu: string[], digest?: string) {
  return deflateSync(JSON.stringify({ frame, menu, digest }), { level: 6 })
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

export async function restoreGame(
  m: Match,
  path: Omit<Step, 'frame'>[],
  load: (revisions: number[]) => Promise<Map<number, Step>>,
  checkpoint?: Game,
) {
  const older = m.version !== version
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
  const verifyAll = older || moves.some((move) => !move.input)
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
      if (!last && moves[pos].parentDigest !== undefined) {
        if (game.recoveryDigest() !== moves[pos].parentDigest) throw mismatch(d.rev)
        continue
      }
      const step = tape?.get(d.rev)
      if (!step) throw mismatch(d.rev)
      const recorded = decode(step)
      const positional = last ? !recorded.menu : !moves[pos].input
      if (recorded.digest !== undefined && (!recorded.menu || recorded.digest !== game.recoveryDigest()))
        throw mismatch(d.rev)
      if ((recorded.digest === undefined || positional) &&
          !legacyMatches(game.frame(), recorded.frame, positional, m.spectators)) throw mismatch(d.rev)
      if (last && recorded.menu) {
        // The saved board may still be open in another tab. Interpret all
        // outstanding wire keys in their original order until the next input.
        const seat = game.actingSeat
        const actual = game.project(seat, false).actions
        const pending = recorded.frame[seat].actions
        if (recorded.frame.corp.decision !== seat || pending.length !== recorded.menu.length ||
            pending.some((a, j) => a.key !== actual[j]?.key)) throw mismatch(d.rev)
        try {
          game.restoreMenu(recorded.menu)
        } catch {
          throw mismatch(d.rev)
        }
      }
    }
  }
  return game
}
