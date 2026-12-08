// One-time maintenance only. Never reconstruct a game to display its log.
import { InvalidBreak, InvalidDiscard, InvalidInstall, InvalidPick } from '../engine/errors.ts'
import { restoreLog, type Message } from '../engine/logMessages.ts'
import { packBoard } from '../engine/playback.ts'
import { sameJSON, type Board } from '../engine/playbackDelta.ts'
import { playedMove, type PlaybackMove } from '../engine/playbackMove.ts'
import type { Frame, MovePlan, View } from '../types.ts'
import { recordedFrame, type ArchiveBase, type Archived } from './boardStorage.ts'
import { privateBoard, type Match } from './model.ts'
import { restorePosition } from './recording.ts'

export const recoveryFailures = ['preference', 'unsupported', 'noChoice', 'invalidPlan', 'boardMismatch', 'ambiguous', 'incompatible'] as const
export type RecoveryFailure = typeof recoveryFailures[number]

const seats = ['corp', 'runner', 'omni', 'spectator'] as const

// Compare the entire historical projection, including the order and visibility
// of every account and event. Do not let newer rules rewrite an old outcome.
function originalBoard(view: View) {
  const board = packBoard(view)
  delete board.receipts
  delete board.boardReceipts
  delete board.runner.memorySources
  for (const change of board.resources ?? []) {
    delete change.owner
    delete change.fundingAt
  }
  for (const cascade of board.cascades ?? []) delete cascade.owner
  for (const event of board.events ?? []) {
    if (event.kind === 'play' || event.kind === 'purge') Reflect.deleteProperty(event, 'clickCost')
    if (event.kind === 'resolve') Reflect.deleteProperty(event, 'owner')
    if (event.kind === 'transfer') Reflect.deleteProperty(event, 'revealAt')
    if (event.kind === 'run' && event.boost) Reflect.deleteProperty(event.boost, 'paymentAt')
  }
  return board
}

// Earlier templates encoded {n} as text. Adapt only the disposable
// projection, and only for identical decimal spellings in the same slot.
function matchNumbers(current: Message, old: Message) {
  if (current.key !== old.key || !current.args || !old.args) return
  for (const [key, value] of Object.entries(current.args)) {
    const prior = old.args[key]
    if (key === 'n' && typeof value === 'number' && String(value) === prior) current.args[key] = prior
    else if (typeof value === 'object' && typeof prior === 'object') matchNumbers(value, prior)
  }
}

function matchesBoard(seat: typeof seats[number], view?: View, saved?: Board) {
  if (!view || !saved) return !view && !saved
  const board = originalBoard(view)
  // The Runner's list of successful central runs was added after v3.
  if (seat === 'runner' && saved.centralRuns === undefined) delete board.centralRuns
  const logs = saved.logMessages
  if (Array.isArray(logs) && board.logMessages?.length === logs.length) {
    for (const [i, line] of board.logMessages.entries()) {
      if (sameJSON(line, logs[i])) continue
      const old = restoreLog(logs[i])
      if (old.raw !== view.log[i]) return false
      matchNumbers(line.message, old.message)
    }
  }
  return sameJSON(board, saved)
}

type Candidate = { key: string; plan: MovePlan }
type Target = Extract<PlaybackMove, { kind: 'discard' }>['targets'][number]

// Reuse only physical copies identified by the actor's original move.
// A print, private placeholder or server slot cannot identify a hand card.
function copies(targets: Target[]) {
  const ids: string[] = []
  for (const target of targets) {
    if (!('uid' in target) || !target.uid) return
    ids.push(target.uid)
  }
  return ids
}

function candidates(game: ReturnType<typeof restorePosition>, before: View, move: Exclude<PlaybackMove, { kind: 'opening' }>) {
  const options: Candidate[] = []
  function add(key: string, plan: MovePlan = {}) {
    const choice = game.playbackMode(move.actor, key)
    if (sameJSON(playedMove(before, key, plan, move.actor, choice), move)) options.push({ key, plan })
  }
  if (move.kind === 'concede' || move.kind === 'cancel-order') return [{ key: move.kind, plan: {} }]
  if (move.kind === 'respond') {
    if (!before.responses) return []
    return ['respond', ...before.responses.map(a => a.key)].map(key => ({ key, plan: {} }))
  }
  if (move.kind === 'discard') {
    const discards = copies(move.targets)
    if (discards) for (const a of before.actions) {
      if (a.discardCount === discards.length && (move.endTurn ? a.kind === 'end-turn' : a.card === discards[0]))
        add(a.key, { discards })
    }
    return options
  }
  for (const { key, breakQuote, serverInstall } of before.actions) {
    add(key)
    if (move.kind === 'break' && breakQuote) add(key, { breakPlan: { ice: breakQuote.ice, subs: move.subroutines } })
    if (move.kind === 'install' && serverInstall) {
      // Both an omitted plan and an explicit "keep all" have no removed
      // cards in playback. The former may stop at a replacement prompt.
      const trashInstalled = copies(move.removed ?? [])
      if (trashInstalled && (trashInstalled.length || (!serverInstall.minimum && !serverInstall.required?.length)))
        add(key, { trashInstalled })
    }
  }
  if (move.kind === 'select' || move.kind === 'order' || move.kind === 'collect') {
    const targets = copies(move.targets)
    if (targets) {
      const picks = targets.map(uid => before.actions.filter(a => a.card === uid))
      if (picks.every(actions => actions.length === 1)) {
        const keys = picks.map(([action]) => action.key)
        add(keys[0], move.kind === 'order' && !move.deck ? { orderKeys: keys } : { pickKeys: keys })
      }
    }
  }
  return options
}

// Every attempt starts from the actual parent. Multiple matches are safe
// only when they agree on the new facts for every recorded audience.
function reproduce(parent: ArchiveBase, base: ArchiveBase, { playback: move }: Archived, match: Match): Frame | RecoveryFailure {
  if (move.kind === 'preference') return 'preference'
  if (move.kind === 'opening' || move.kind === 'legacy' || move.kind === 'private' || !parent.state.engine) return 'unsupported'
  const { actor } = move
  // A room can change spectator policy after the recorded move.
  const historical = { ...match, spectators: !!parent.boards.spectator }
  const game = restorePosition(parent, historical)
  const before = privateBoard(game.project(actor, false, !!match.room), actor)
  const options = candidates(game, before, move)
  if (!options.length) return 'noChoice'
  let result: Frame | undefined
  let failure: RecoveryFailure = 'invalidPlan'
  for (const [i, { key, plan }] of options.entries()) {
    const attempt = i ? restorePosition(parent, historical) : game
    try {
      attempt.apply(actor, key, plan)
    } catch (error) {
      if (error instanceof InvalidBreak || error instanceof InvalidDiscard ||
          error instanceof InvalidInstall || error instanceof InvalidPick) continue
      throw error
    }
    const frame = attempt.frame(!!match.room)
    if (!seats.every(s => matchesBoard(s, frame[s], base.boards[s]))) {
      failure = 'boardMismatch'
      continue
    }
    if (result && !seats.every(s => !base.boards[s] || sameJSON(packBoard(result![s]!), packBoard(frame[s]!)))) return 'ambiguous'
    result = frame
  }
  return result ?? failure
}

// Leave unmatched positions unmarked so a later run can still recover
// them. Only an opening with no outstanding debits can be upgraded as-is.
export function enrichReceipts(parent: ArchiveBase | undefined, base: ArchiveBase, saved: Archived, match: Match): Frame | RecoveryFailure {
  if (!parent) {
    const frame = recordedFrame(base, saved)
    for (const seat of seats) {
      const view = frame[seat]
      if (!view) continue
      if (view.resources?.length || view.cascades?.length || view.logCount === undefined) return 'unsupported'
      view.receipts = true
    }
    return frame
  }
  try {
    return reproduce(parent, base, saved, match)
  } catch {
    // Retired rules and incomplete plans may no longer be playable.
    // Original checksums and masks are verified before this recovery path.
    return 'incompatible'
  }
}
