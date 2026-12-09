import { MessageError } from './messageError.ts'
import { isCardBack, maxReplayBytes, playbackVersion, replayFormatVersion, type PlaybackTape, type Tape } from '../protocol.ts'
import type { Face, Player, View } from '../types.ts'
import { winLabels } from '../outcomes.ts'
import { english, joinMessages, msg, type Message } from './messages.ts'
import { moveMessage, readPlaybackMove, validPlaybackMove, type PlaybackMove } from './playbackMove.ts'
import { applyBoard, boardDelta, playbackFields as fields, type Board } from './playbackDelta.ts'
import { object, checkStoredBoard } from './replayBoard.ts'
import { compactView, restoreView } from './recordedMessages.ts'

export function invalidPosition(move: number) {
  return new MessageError(msg('Invalid position or unavailable card at move {0}.', move))
}

const utf8 = new TextEncoder()

function visibleCard({ selected, hosted, ...face }: Face): Face {
  return hosted ? { ...face, hosted: hosted.map(visibleCard) } : face
}
function visiblePlayer({ identityAbility, identity, hand, discard, scored, other, ...state }: Player): Player {
  return { ...state, identity: visibleCard(identity), hand: hand.map(visibleCard), discard: discard.map(visibleCard),
    scored: scored.map(visibleCard), other: other.map(visibleCard) }
}

// Works on both the expanded board and the private compact frame. In the
// latter case no live prompt or offered action is decoded, even on the server.
export function playbackBoard(view: View) {
  const board = Object.fromEntries(fields.flatMap(key => view[key] === undefined ? [] : [[key, view[key]]]))
  board.corp = visiblePlayer(view.corp)
  board.runner = visiblePlayer(view.runner)
  board.rig = view.rig.map(visibleCard)
  board.servers = view.servers.map(({ root, ice, ...site }) =>
    ({ ...site, root: root.map(visibleCard), ice: ice.map(visibleCard) }))
  if (view.focus) board.focus = visibleCard(view.focus)
  if (view.winCondition && view.reason === winLabels[view.winCondition]) delete board.reason
  return board as Pick<View, typeof fields[number]>
}

export function packBoard(view: View) {
  const { actions, ...board } = compactView({ ...playbackBoard(view), log: view.log, actions: [] } as View) as View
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

// Use the same encoder for stored matches, demonstrations and downloads.
// Request boards lazily so timing-only revisions cost no projection work.
export function playbackWriter(
  { version, perspective, branch, cardBacks }: Pick<PlaybackTape, 'version' | 'perspective' | 'branch' | 'cardBacks'>,
  tooLarge = () => new Error('Replay exceeds 32 MiB.'),
) {
  const tape: PlaybackTape = { formatVersion: playbackVersion, version, perspective, branch, cardBacks, steps: [] }
  let previous: Board | undefined
  // Leave space for the RPC envelope and optional report cursor.
  let bytes = 1024 + utf8.encode(JSON.stringify(tape)).byteLength
  let expanded = 0
  function append(move: PlaybackMove, project: () => Board, reported = false) {
    if (!validPlaybackMove(move)) throw Error('Invalid recorded move')
    if (move.kind !== 'preference') {
      const board = project()
      const entry = { move: visibleMove(move, perspective), board: boardDelta(previous, board) }
      bytes += utf8.encode(JSON.stringify(entry)).byteLength + 1
      expanded += utf8.encode(boardJSON(board)).byteLength
      if (bytes > maxReplayBytes || expanded > maxReplayBytes) throw tooLarge()
      tape.steps.push(entry)
      previous = board
    }
    if (reported) tape.reportedMove = tape.steps.length - 1
  }
  return { tape, append }
}

function boardJSON(board: Board) {
  return JSON.stringify({ ...board, actions: [] })
}

export function playbackTape(tape: Tape): PlaybackTape {
  const { reportedMove, moves, views } = tape
  if (!views.length || views.length !== (moves ?? tape.decisionMessages)?.length)
    throw Error('This replay is missing positions or decisions.')
  const writer = playbackWriter(tape)
  for (const [i, view] of views.entries())
    writer.append(moves ? moves[i] : importedMove(tape, i), () => packBoard(view), reportedMove === i)
  return writer.tape
}

export function scopedMessage(move: PlaybackMove): Message {
  const label = moveMessage(move)
  return move.kind === 'opening' || move.kind === 'private' ? label : joinMessages([msg(move.actor), label])
}

// Adapt a read-only recording to the board renderer. The file validator
// bounds nested trees before restoreView visits any hosted cards.
export function restorePlayback(file: PlaybackTape, validateBoard: (board: unknown, index: number) => void = checkStoredBoard): Tape {
  const { formatVersion, version, perspective, branch, cardBacks, reportedMove, steps } = file
  if (formatVersion !== playbackVersion || !object(file) || 'views' in file || 'moves' in file || 'decisions' in file || 'decisionMessages' in file ||
      typeof version !== 'string' || version.length > 8192 || !['corp', 'runner', 'omni'].includes(perspective) ||
      !Number.isSafeInteger(branch) || branch < 0 || branch > 1_000_000 ||
      !Array.isArray(steps) || !steps.length || steps.length > 30_000 ||
      (reportedMove !== undefined && (!Number.isSafeInteger(reportedMove) || reportedMove < 0 || reportedMove >= steps.length)) ||
      (cardBacks !== undefined && (!object(cardBacks) || !isCardBack(cardBacks.corp) || !isCardBack(cardBacks.runner))))
    throw Error('This file is missing a valid replay header.')
  const views: View[] = [], moves: PlaybackMove[] = [], decisionMessages: Message[] = []
  let previous: Board | undefined
  // A small patch stream can describe arbitrarily many copies of a large
  // position. Charge the reconstructed size before allocating each copy.
  let remaining = maxReplayBytes
  for (const [i, step] of steps.entries()) {
    if (!object(step)) throw Error('This replay is missing positions or decisions.')
    const { board } = step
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
    views.push(view)
    moves.push(move)
    decisionMessages.push(scopedMessage(move))
  }
  const { opponentClicks } = file
  if (opponentClicks !== undefined && (!views.at(-1)?.winner || perspective === 'omni' || !object(opponentClicks) ||
      ![opponentClicks.basicDraw, opponentClicks.basicCredit].every(n => Number.isSafeInteger(n) && n >= 0) ||
      opponentClicks.basicDraw + opponentClicks.basicCredit >= steps.length))
    throw Error('This file is missing a valid replay header.')
  return { formatVersion: replayFormatVersion, version, perspective, branch,
    ...(opponentClicks && { opponentClicks: { basicDraw: opponentClicks.basicDraw, basicCredit: opponentClicks.basicCredit } }),
    cardBacks: cardBacks && { corp: cardBacks.corp, runner: cardBacks.runner },
    ...(reportedMove !== undefined && { reportedMove }), moves, views, decisionMessages, decisions: decisionMessages.map(english) }
}
