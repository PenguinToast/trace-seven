import { Match as Game } from '../engine.ts'
import { checkPlayable } from '../engine/interruption.ts'
import type { PieceBindings } from '../engine/restore/positionLinks.ts'
import { restoreEngine } from '../engine/restore/engineState.ts'
import { expandArchive, materializePosition, offerFingerprint, readStored, type Archived, type ArchiveBase } from './boardStorage.ts'
import type { PlaybackMove } from '../engine/playbackMove.ts'
import type { InitialTiming } from '../engine/timing.ts'
import { scenarioFor } from '../story/index.ts'
import type { Puzzle } from '../puzzles/types.ts'
import type { Side, Frame } from '../types.ts'
import { version } from '../version.ts'
import type { Match } from './model.ts'
import { check, Invalid } from './validation.ts'
import { recoverBranch } from './nativeArchive.ts'

type ResumeHeader = Pick<Archived, 'build' | 'offer' | 'playback'>
export type Step = { rev: number; parent: number; side: Side; frame: Uint8Array }
export type Recording = { recordedAt?: number; caption?: import('../engine/messages.ts').Message; playback: PlaybackMove; frame: Frame }

export function deal(m: Match, puzzle?: Puzzle, timing?: InitialTiming, choiceKey?: string) {
  check(m.puzzle === puzzle?.id, 'This puzzle is no longer available.')
  const scenario = m.heist ? { setup: m.setup!, heist: m.heist } : scenarioFor(m)
  const corp = m.seats.corp.deck!, runner = m.seats.runner.deck!
  // Rooms validate both decks against the announced format. A solo or
  // prepared opponent's deck label need not describe a public restriction.
  const format = m.room && corp.format === runner.format ? corp.format : undefined
  const game = new Game(m.seed, corp, runner, scenario, puzzle, !!m.room && m.spectators, format, timing)
  game.upgradeMenu(m.id, m.branch, choiceKey)
  return game
}

export class IncompatibleHeist extends Invalid {
  constructor(rev: number) {
    super('This heist used earlier rules and cannot resume at revision ' + rev + '. To end it, open Match or Menu and choose Concede.')
  }
}

export function restorePosition(base: ArchiveBase, m: Match, bindings?: PieceBindings): Game {
  if (!base.state.engine) throw Error('Missing playable state')
  return restoreEngine(base.state.engine, base.boards, {
    bindings, seed: m.seed,
    cardPoolVersion: m.cardPoolVersion,
    lists: { corp: m.seats.corp.deck!.cards, runner: m.seats.runner.deck!.cards },
    spectators: !!m.room && m.spectators,
    job: m.heist?.job,
    intel: m.setup?.heistIntel,
  })
}

// Rewind targets and the live head must both project a complete legal
// offer. A different build may issue fresh keys, even on an ancestor.
export function restoreOffer(base: ArchiveBase, m: Match, stored: ResumeHeader, choiceKey?: string, bindings?: PieceBindings) {
  const game = restorePosition(base, m, bindings)
  checkPlayable(game)
  const fingerprint = () => offerFingerprint(game.project(game.actingSeat, false, !!m.room), game.menu())
  const previous = fingerprint()
  if (stored.offer !== previous) check(stored.build !== version)
  const current = !m.pendingTiming && game.refreshCardOffer() ? fingerprint() : previous
  game.upgradeMenu(m.id, m.branch, choiceKey)
  if (stored.offer !== current) {
    // Reopening the same old position after a wording-only update must
    // produce the same replacement keys. Use the terms, never the build.
    game.reissueMenu(current)
  }
  return game
}

function resume(base: ArchiveBase, m: Match, stored: ResumeHeader, choiceKey?: string, bindings?: PieceBindings) {
  const game = restoreOffer(base, m, stored, choiceKey, bindings)
  if (m.pendingTiming) game.refreshLegacyPreparation(m.pendingTiming)
  game.resumeTiming()
  return { game, base, playback: stored.playback }
}

export type ParentPosition = { state: ArchiveBase['state']; bytes: Uint8Array }

// A position checksum covers the resulting state, not the delta itself.
// Only reuse a parent for the identical stored row. Projecting the boards
// still verifies that checksum and opens fresh choices for the new branch.
export function restoreParent(m: Match, step: Step, parent: ParentPosition, choiceKey: string) {
  if (step.rev !== m.head || Buffer.compare(step.frame, parent.bytes)) return
  try {
    const stored = readStored(step.frame)
    if ((stored.base ?? -1) !== step.parent || stored.build !== version) return
    return resume(materializePosition(step.rev, parent.state, stored), m, stored, choiceKey)
  } catch {
    // Recover from the full recorded line on a cache mismatch.
    return
  }
}

export function restoreGame(m: Match, path: Step[], base?: ArchiveBase, choiceKey?: string) {
  const differentBuild = m.version !== version
  const failure = differentBuild
    ? 'This match used earlier rules and cannot resume. Start a new match or rewind to an earlier decision.'
    : 'Could not reproduce this save. The recorded match was preserved.'
  const mismatch = (rev: number) => differentBuild && m.heist
    ? new IncompatibleHeist(rev) : new Invalid(failure + ' First mismatch at revision ' + rev + '.')
  check((base !== undefined || path[0]?.rev === 0) && path.at(-1)?.rev === m.head, failure)
  // Complete branches can be folded natively. Short continuations keep
  // their existing in-memory parent without serializing it across the FFI.
  const recovered = !base && recoverBranch(path)
  let stored: ResumeHeader | undefined
  if (recovered) {
    base = recovered.base
    stored = recovered.stored
  } else {
    for (const { rev, parent, frame } of path) {
      try {
        check(parent === (base?.rev ?? -1))
        const row = readStored(frame)
        base = expandArchive(row, rev, base)
        stored = row
      } catch { throw mismatch(rev) }
    }
  }
  try {
    check(base && base.rev === m.head && stored)
    return resume(base, m, stored, choiceKey, recovered ? recovered.bindings : undefined)
  } catch { throw mismatch(m.head) }
}
