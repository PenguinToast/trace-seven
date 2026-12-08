import { Match as Game } from '../engine.ts'
import { checkPlayable } from '../engine/interruption.ts'
import { restoreEngine } from './engineState.ts'
import { expandArchive, offerFingerprint, readStored, type Archived, type ArchiveBase } from './boardStorage.ts'
import type { PlaybackMove } from '../engine/playbackMove.ts'
import { scenarioFor } from '../story/index.ts'
import { findPuzzle } from '../puzzles/index.ts'
import type { Side, Frame } from '../types.ts'
import { releaseNumber, version } from '../version.ts'
import type { Match } from './model.ts'
import { check, Invalid } from './validation.ts'

export type Step = { rev: number; parent: number; side: Side; frame: Uint8Array }
export type FrameRow = Pick<Step, 'rev' | 'frame'>
export type Recording = { caption?: import('../engine/messages.ts').Message; playback: PlaybackMove; frame: Frame }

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

export function restoreGame(
  m: Match, path: Step[], base?: ArchiveBase, rulesRelease = releaseNumber,
) {
  // An older replica must not advance a newer rules release during rollout.
  const older = m.version !== version
  check(!older || (m.rulesRelease ?? 0) <= rulesRelease,
    'This match uses a newer game release. Reconnect after the rollout to continue.')
  const failure = older
    ? 'This match used earlier rules and cannot resume. Start a new match or rewind to an earlier decision.'
    : 'Could not reproduce this save. The recorded match was preserved.'
  const mismatch = (rev: number) => older && m.heist
    ? new IncompatibleHeist(rev) : new Invalid(failure + ' First mismatch at revision ' + rev + '.')
  check((base !== undefined || path[0]?.rev === 0) && path.at(-1)?.rev === m.head, failure)
  // Fold the missing deltas, then open only the destination's decision.
  let stored: Archived | undefined
  for (const { rev, parent, frame } of path) {
    try {
      check(parent === (base?.rev ?? -1))
      stored = readStored(frame)
      base = expandArchive(stored, rev, base)
    } catch { throw mismatch(rev) }
  }
  try {
    check(base && base.rev === m.head && stored)
    return { game: restoreOffer(base, m, stored), base }
  } catch { throw mismatch(m.head) }
}
