// One-time maintenance only. Never reconstruct a game to display its log.
import { packBoard } from '../engine/playback.ts'
import { sameJSON } from '../engine/playbackDelta.ts'
import { playedMove } from '../engine/playbackMove.ts'
import type { Frame, MovePlan, View } from '../types.ts'
import { recordedFrame, type ArchiveBase, type Archived } from './boardStorage.ts'
import { privateBoard, type Match } from './model.ts'
import { restorePosition } from './recording.ts'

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

// Old saves have a visible move, not an input key. Try only legal choices
// that produce that move from the actual parent. Every attempt starts from
// the same saved decision, so one incompatible step cannot affect the next.
function reproduce(parent: ArchiveBase, base: ArchiveBase, { playback: move }: Archived, match: Match) {
  if (move.kind === 'opening' || move.kind === 'preference' || move.kind === 'legacy') return
  const { actor } = move
  // A room can change spectator policy after the recorded move.
  const historical = { ...match, spectators: !!parent.boards.spectator }
  const game = restorePosition(parent, historical)
  const before = privateBoard(game.project(actor, false, !!match.room), actor)
  const options: { key: string; plan: MovePlan }[] = []
  if (move.kind === 'concede' || move.kind === 'cancel-order') options.push({ key: move.kind, plan: {} })
  else if (move.kind === 'respond') {
    if (!before.responses) return
    options.push({ key: 'respond', plan: {} })
    for (const action of before.responses) options.push({ key: action.key, plan: {} })
  } else for (const action of before.actions) {
    const { key, breakQuote } = action
    const choice = game.playbackMode(actor, key)
    if (sameJSON(playedMove(before, key, {}, actor, choice), move)) options.push({ key, plan: {} })
    else if (move.kind === 'break' && breakQuote) {
      const plan = { breakPlan: { ice: breakQuote.ice, subs: move.subroutines } }
      if (sameJSON(playedMove(before, key, plan, actor, choice), move)) options.push({ key, plan })
    }
  }
  let result: Frame | undefined
  for (const [i, { key, plan }] of options.entries()) {
    const attempt = i ? restorePosition(parent, historical) : game
    attempt.apply(actor, key, plan)
    const frame = attempt.frame(!!match.room)
    if (!seats.every(s => frame[s] ? sameJSON(originalBoard(frame[s]), base.boards[s]) : !base.boards[s])) continue
    if (result && !seats.every(s => !base.boards[s] || sameJSON(packBoard(result![s]!), packBoard(frame[s]!)))) return
    result = frame
  }
  return result
}

// Leave unmatched positions unmarked so a later run can still recover
// them. Only an opening with no outstanding debits can be upgraded as-is.
export function enrichReceipts(parent: ArchiveBase | undefined, base: ArchiveBase, saved: Archived, match: Match): Frame | undefined {
  if (!parent) {
    const frame = recordedFrame(base, saved)
    for (const seat of seats) {
      const view = frame[seat]
      if (!view) continue
      if (view.resources?.length || view.cascades?.length || view.logCount === undefined) return
      view.receipts = true
    }
    return frame
  }
  if (!parent.state.engine) return
  try {
    return reproduce(parent, base, saved, match)
  } catch {
    // Retired rules and incomplete plans may no longer be playable.
    // Original checksums and masks are verified before this recovery path.
    return
  }
}
