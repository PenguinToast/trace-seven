import { ReplayReadError } from './messageError.ts'
import { tableAnimations, isCardBack, maxReplayBytes, playbackVersion, replayFormatVersion, validRecordedAt, type PlaybackTape, type ReplayHeader, type Tape } from '../protocol.ts'
import type { View } from '../types.ts'
import { winLabels } from '../outcomes.ts'
import { english, joinMessages, msg, type Message } from './messages.ts'
import { moveMessage, readPlaybackMove, validPlaybackMove, type PlaybackMove } from './playbackMove.ts'
import { applyBoard, boardDelta, sameJSON, type Board } from './playbackDelta.ts'
import { playbackBoard } from './playbackBoard.ts'
import { object, checkStoredBoard } from './replayBoard.ts'
import { collectReplayPrintings } from './replayPrintings.ts'
import { compactView, restoreView } from './recordedMessages.ts'
import type { compactLog } from './logMessages.ts'

export { playbackBoard }

export function invalidPosition(move: number) {
  return new ReplayReadError(msg('Invalid position or unavailable card at move {0}.', move))
}

const utf8 = new TextEncoder()

export function packBoard(view: View, saveLine?: typeof compactLog) {
  const { actions, ...board } = compactView({ ...playbackBoard(view), log: view.log, actions: [] } as View, saveLine) as View
  return board
}

export function visibleMove(move: PlaybackMove, perspective: Tape['perspective']): PlaybackMove {
  return move.kind === 'opening' || perspective === 'omni' || perspective === move.actor
    ? move : { kind: 'private', actor: move.actor }
}

// Files prior to v3 only recorded a display message. Never guess what
// rule was chosen, or extract a hidden selection from a different seat.
function importedMove(tape: Tape, i: number): PlaybackMove {
  if (!i) return { kind: 'opening' }
  const message = tape.decisionMessages?.[i]
  if (!message || english(message) !== tape.decisions[i]) throw Error('Inconsistent recorded decisions')
  const actor = message.key === 'corp decision' ? 'corp' : message.key === 'runner decision' ? 'runner' : undefined
  if (actor) return { kind: 'private', actor }
  if (message.key === '@join' && message.args?.separator === ' · ') {
    const seat = message.args[0], body = message.args[1]
    if (typeof seat === 'object' && (seat.key === 'corp' || seat.key === 'runner') &&
        typeof body === 'object' && Object.keys(message.args).length === 3)
      return { kind: 'legacy', actor: seat.key, message: body }
  }
  return { kind: 'legacy', actor: tape.views[i - 1].decision, message }
}

// An unchanged empty event window is still encoded as a patch. Only the
// viewer's actual board can make a private move's timestamp visible.
function visibleTime(at: number | undefined, move: PlaybackMove, before: unknown, after: unknown) {
  return at !== undefined && move.kind === 'private' && sameJSON(before, after) ? undefined : at
}

// Request boards lazily so timing-only revisions cost no projection work.
export function playbackWriter({ version, perspective, branch, deckFormats, cardBacks, cardAnimations, printings }: ReplayHeader,
  tooLarge = () => new Error('Replay exceeds 32 MiB.')) {
  const tape: PlaybackTape = { formatVersion: playbackVersion, version, perspective, branch, cardBacks,
    deckFormats, cardAnimations: tableAnimations(cardAnimations), steps: [] }
  const recordPrints = collectReplayPrintings(printings, tape)
  let previous: Board | undefined
  // Keep the same transfer headroom as the native writer.
  let bytes = 1024 + utf8.encode(JSON.stringify(tape)).byteLength
  let expanded = 0
  function append(move: PlaybackMove, project: () => Board, recordedAt?: number) {
    if (!validPlaybackMove(move)) throw Error('Invalid recorded move')
    if (move.kind !== 'preference') {
      const board = project()
      const visible = visibleMove(move, perspective)
      const entry = { move: visible, board: boardDelta(previous, board),
        recordedAt: visibleTime(recordedAt, visible, previous, board) }
      bytes += utf8.encode(JSON.stringify(entry)).byteLength + 1
      if (recordPrints) bytes += recordPrints(board)
      expanded += utf8.encode(boardJSON(board)).byteLength
      if (bytes > maxReplayBytes || expanded > maxReplayBytes) throw tooLarge()
      tape.steps.push(entry)
      previous = board
    }
  }
  return { tape, append }
}

function boardJSON(board: Board) {
  return JSON.stringify({ ...board, actions: [] })
}

export function playbackTape(tape: Tape): PlaybackTape {
  const { moves, views } = tape
  if (!views.length || views.length !== (moves ?? tape.decisionMessages)?.length)
    throw Error('This replay is missing positions or decisions.')
  const writer = playbackWriter(tape)
  for (const [i, view] of views.entries())
    writer.append(moves ? moves[i] : importedMove(tape, i), () => packBoard(view), tape.recordedAt?.[i] ?? undefined)
  return writer.tape
}

export function scopedMessage(move: PlaybackMove, before?: View): Message {
  const label = moveMessage(move, before)
  return move.kind === 'opening' || move.kind === 'private' ? label : joinMessages([msg(move.actor), label])
}

// Adapt a read-only recording to the board renderer. The file validator
// bounds nested trees before restoreView visits any hosted cards.
export function restorePlayback(file: PlaybackTape, validateBoard: (board: unknown, index: number) => void = checkStoredBoard): Tape {
  const { formatVersion, version, perspective, branch, deckFormats, cardBacks, steps } = file
  if (formatVersion !== playbackVersion || !object(file) || 'views' in file || 'moves' in file || 'decisions' in file || 'decisionMessages' in file ||
      typeof version !== 'string' || version.length > 8192 || !['corp', 'runner', 'omni'].includes(perspective) ||
      !Number.isSafeInteger(branch) || branch < 0 || branch > 1_000_000 ||
      !Array.isArray(steps) || !steps.length || steps.length > 30_000 ||
      (deckFormats !== undefined && (!object(deckFormats) ||
        ![deckFormats.corp, deckFormats.runner].every(id => typeof id === 'string' && id.length <= 256))) ||
      (file.cardAnimations !== undefined && !object(file.cardAnimations)) ||
      (file.printings !== undefined && !object(file.printings)) ||
      (cardBacks !== undefined && (!object(cardBacks) || !isCardBack(cardBacks.corp) || !isCardBack(cardBacks.runner))))
    throw Error('This file is missing a valid replay header.')
  const views: View[] = [], moves: PlaybackMove[] = [], decisionMessages: Message[] = []
  const times: (number | null)[] = []
  const art: Pick<Tape, 'printings'> = {}
  const recordPrints = collectReplayPrintings(file.printings, art)
  let previous: Board | undefined
  // A small patch stream can describe arbitrarily many copies of a large
  // position. Charge the reconstructed size before allocating each copy.
  let remaining = maxReplayBytes
  for (const [i, step] of steps.entries()) {
    if (!object(step)) throw Error('This replay is missing positions or decisions.')
    const { board, recordedAt } = step
    if (!validRecordedAt(recordedAt)) throw invalidPosition(i)
    const move = readPlaybackMove(step.move)
    if ((i === 0) !== (move.kind === 'opening') || move.kind === 'preference' ||
        (move.kind !== 'private' && visibleMove(move, perspective) !== move))
      throw Error('This replay is missing positions or decisions.')
    let view: View
    try {
      previous = applyBoard(previous, board)
      const encoded = boardJSON(previous)
      remaining -= utf8.encode(encoded).byteLength
      if (remaining < 0) throw Error()
      // restoreView expands labels in place. The next patch must still
      // see compact values, including for unchanged nested card arrays.
      const compact = { ...structuredClone(previous), actions: [] }
      validateBoard(compact, i)
      view = restoreView(compact)
    } catch {
      if (remaining < 0) throw Error('Replay exceeds 32 MiB.')
      throw invalidPosition(i)
    }
    if (perspective !== 'omni' && (view.side !== perspective || view.corp.deckOrder || view.runner.deckOrder))
      throw Error('The positions do not match the replay perspective.')
    if (view.winCondition && !view.reason) view.reason = winLabels[view.winCondition]
    recordPrints?.(view)
    times.push(visibleTime(recordedAt, move, views.at(-1), view) ?? null)
    views.push(view)
    moves.push(move)
    decisionMessages.push(scopedMessage(move, views[i - 1]))
  }
  return { formatVersion: replayFormatVersion, version, perspective, branch, ...art,
    ...(times.some(at => at !== null) && { recordedAt: times }),
    deckFormats: deckFormats && { corp: deckFormats.corp, runner: deckFormats.runner },
    cardAnimations: tableAnimations(file.cardAnimations),
    cardBacks: cardBacks && { corp: cardBacks.corp, runner: cardBacks.runner },
    moves, views, decisionMessages, decisions: decisionMessages.map(english) }
}
