import { Match as Game } from '../engine.ts'
import { checkPlayable } from '../engine/interruption.ts'
import { restoreEngine } from './engineState.ts'
import { restoreLegacyGame } from './legacy/recording.ts'
import { expandArchive, isStored, offerFingerprint, readStored, type Archived, type ArchiveBase } from './boardStorage.ts'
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
  return restoreLegacyGame(path, head, load, { checkpoint, deal: () => deal(m), older, verifyAll, mismatch })
}
