import { isDeepStrictEqual } from 'node:util'
import { deflateSync, inflateSync } from 'node:zlib'
import { Match as Game } from '../engine.ts'
import { compactFrame, restoreFrame } from '../engine/recordedMessages.ts'
import { compactReplayVersion } from '../protocol.ts'
import { promoteFrame } from '../engine/promoteReplay.ts'
import type { PlaybackMove } from '../engine/playbackMove.ts'
import type { ReplayInput } from '../engine/replay.ts'
import { scenarioFor } from '../story/index.ts'
import { findPuzzle } from '../puzzles/index.ts'
import type { Side, Frame } from '../types.ts'
import { releaseNumber, version } from '../version.ts'
import type { Match } from './model.ts'
import { check, Invalid } from './validation.ts'

export type Step = { rev: number; parent: number; side: Side; key: string; frame: Uint8Array }
export type FrameRow = Pick<Step, 'rev' | 'frame'>
export type Move = { labelMessage?: import('../engine/messages.ts').Message; key: string; input: ReplayInput; parentDigest?: string }
export type Recording = { playback?: PlaybackMove; frame: Frame; menu?: string[]; digest?: string; build?: string }

// Keep engine metadata outside the views. The small move, stored
// in steps.key, lets a restart under the same rules skip inflating older frames.
export function encode(frame: Frame, menu: string[], digest?: string, build = version, playback?: PlaybackMove) {
  return deflateSync(JSON.stringify({ formatVersion: compactReplayVersion, frame: compactFrame(frame), menu, digest, build, playback }), { level: 6 })
}
// Only read shared board fields until decode() has restored the private
// captions. An untrusted download uses the separate file schema.
type StoredRecording = Omit<Recording, 'frame'> & (
  | { formatVersion?: undefined; frame: Frame }
  | { formatVersion: typeof compactReplayVersion; frame: ReturnType<typeof compactFrame> }
)
export function unpack(s: Pick<Step, 'frame'>): StoredRecording {
  const value = JSON.parse(inflateSync(s.frame).toString())
  check(value?.frame, 'Missing recorded board')
  if (value.formatVersion !== undefined) {
    check(value.formatVersion === compactReplayVersion, 'This replay format version is unsupported. Try a newer version of Trace Seven.')
  }
  return value
}
export function decode(s: Pick<Step, 'frame'>): Recording {
  const value = unpack(s)
  const frame = value.formatVersion === compactReplayVersion ? restoreFrame(value.frame) : value.frame
  promoteFrame(frame)
  return { ...value, frame }
}
export function moveFrom(key: string): Move {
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

// A rewind or an off-turn setting can change the match version without
// replacing this board. Only its producing build can establish that an
// offer is old.
function restoreOffer(game: Game, { frame, build, menu }: Recording) {
  check(menu && typeof build === 'string' && build.length)
  const seat = game.actingSeat
  const saved = frame[seat]
  check(frame.corp.decision === seat && saved.decision === seat &&
    Array.isArray(menu) && saved.actions.length === menu.length &&
    new Set(menu).size === menu.length && menu.every(id => typeof id === 'string') &&
    saved.actions.every((a, j) => a.key === game.wireKey(j)))

  const canReissue = build !== version
  const available = new Set(game.menu())
  if (menu.length === available.size && menu.every(id => available.has(id))) {
    game.restoreMenu(menu)
    if (!canReissue) return
    // A cost or target in the question can change even when all of
    // the answers retain their semantic IDs.
    const current = game.project(seat, false)
    // An older board may have different display metadata for the same
    // canonical offer. Keep the wire keys when the choices are unchanged.
    // Reconstructed labels have a different property order. Compare the
    // JSON values while preserving array order, prices and targets.
    const offer = (actions: typeof saved.actions) => JSON.parse(JSON.stringify(actions, (key, value) =>
      key === 'message' || key.endsWith('Message') || key === 'defaultDecline' ? undefined : value))
    if (saved.prompt === current.prompt && isDeepStrictEqual(offer(saved.actions), offer(current.actions))) return
  }
  check(canReissue)
  game.reissueMenu(version)
}

type RestoreOptions = { checkpoint?: Game; verifyAll?: boolean; rulesRelease?: number }

export async function restoreGame(
  m: Match,
  path: Omit<Step, 'frame'>[],
  load: (revisions: number[]) => Promise<Map<number, FrameRow>>,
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
  let game: Game
  try {
    game = checkpoint ?? deal(m)
  } catch {
    throw mismatch(path[0].rev)
  }
  // The checkpoint or opening deal is already applied. Each subsequent
  // semantic move carries the digest of the position it was made from.
  for (let i = 1; i < path.length; i++) {
    const d = path[i]
    let move: Move
    try {
      move = moveFrom(d.key)
      check(typeof move.parentDigest === 'string')
    } catch {
      throw mismatch(d.rev)
    }
    if ((verifyAll || older) && game.recoveryDigest() !== move.parentDigest) throw mismatch(path[i - 1].rev)
    try {
      game.resume(d.side, move.input)
    } catch {
      throw mismatch(d.rev)
    }
  }
  // Only the head has no outgoing move. Its original menu also protects
  // players who still have the previous build's offer open in another tab.
  const head = (await load([m.head])).get(m.head)
  try {
    check(head)
    const saved = decode(head)
    check(saved.digest === game.recoveryDigest())
    restoreOffer(game, saved)
  } catch {
    throw mismatch(m.head)
  }
  return game
}
