import { native } from '../engine/native.ts'
import { rival } from '../protocol.ts'
import { canStepOpponent, recordOpponentMove } from './opponentSteps.ts'
import type { Frame, Side, View } from '../types.ts'
import { canRewindFree, type Match } from './model.ts'
import { check } from './validation.ts'

// Propose the complete new pointer before restoring. Do not mutate shared
// puzzle or undo metadata on the old branch if the target is unreadable.
type Fork = {
  kind: 'fork'
  head: number
  revision: number
  branch: number
  free?: Match['freeRewind'] | null
  puzzle?: {
    through?: number | null
    restarts?: number | null
    rewinds?: number | null
    line?: number | null
  } | null
}
type Transition = Fork | { kind: 'invalid' | 'locked' | 'vote' }

export function proposeBranch(m: Match, to: number, by: Side, restart: boolean): Fork | undefined {
  // Eligibility, consent, and the parent chain are checked in the transaction.
  const line = m.puzzlePlan && (m.memory.puzzle?.line ?? m.puzzlePlan.tieBreak)
  const lines = m.puzzlePlan?.scripts.length
  const puzzle = m.puzzle ? { through: m.puzzleOpeningThrough, restarts: m.puzzleRestarts,
    rewinds: m.puzzleRewinds, line, lines, restart } : undefined
  if (native) {
    const result = native<Transition>('timeline', {
      head: m.head, revision: m.revision, branch: m.branch, free: m.freeRewind, by, to,
      vote: !!m.rewind, finished: !!m.winner, heist: !!m.heist, multiplayer: !!m.room, puzzle,
    })
    check(result.kind !== 'invalid', 'Choose an earlier decision on this timeline')
    check(result.kind !== 'locked', 'You can only rewind your own moves since the last reveal or Corp decision.')
    return result.kind === 'fork' ? result : undefined
  }
  const free = canRewindFree(m, by, to)
  if (m.room && !m.rewind && !free) return
  if (puzzle) {
    if (to < (puzzle.through ?? 0)) puzzle.through = to
    if (restart && to === 0) {
      puzzle.restarts = (puzzle.restarts ?? 0) + 1
      if (line !== undefined && lines) puzzle.line = (line + 1) % lines
    } else puzzle.rewinds = (puzzle.rewinds ?? 0) + 1
  }
  return {
    kind: 'fork', head: to, revision: m.revision + 1, branch: m.branch + 1,
    free: !m.rewind && free && m.freeRewind?.to !== to ? m.freeRewind : undefined, puzzle,
  }
}

export function applyBranch(m: Match, { free, puzzle, head }: Fork, restart: boolean) {
  if (!free) delete m.freeRewind
  else m.freeRewind = free
  if (!puzzle) return
  if (puzzle.through != null) m.puzzleOpeningThrough = puzzle.through
  if (puzzle.rewinds != null) m.puzzleRewinds = puzzle.rewinds
  if (puzzle.restarts != null) m.puzzleRestarts = puzzle.restarts
  // Rewind to a tied puzzle position does not rotate the script. Only
  // a fresh attempt from the opening can change the chosen reply.
  if (restart && head === 0 && m.puzzlePlan && puzzle.line != null) m.puzzlePlan.tieBreak = puzzle.line
}

type Prior = Record<Side, Pick<View, 'eventCount' | 'phase'>>
type UpdatedHead = {
  head: number
  free: Match['freeRewind'] | null
  through: number | null
  opponent: Match['opponentMove'] | null
}

function visibleChanges(m: Match, actor: Side, prior: Prior, frame: Frame, preference: boolean) {
  const bot = m.seats[actor].owner === 'AI' ? actor : rival(actor)
  const human = rival(bot)
  if (!canStepOpponent(m, human)) return
  const before = prior[human], after = frame[human]
  const added = (after.eventCount ?? 0) - (before.eventCount ?? 0)
  // A seat's event count can advance even when its rolling window is full.
  // Never supply card details, the other transcript or a private draw.
  const events = added > 0 ? after.events?.slice(-added).map(e => [e.kind,
    e.kind === 'effect' ? e.type : e.kind === 'draw' && e.cause?.kind === 'rule' ? e.cause.rule : null]) : undefined
  return { botNext: after.decision === bot, preference, mulligan: before.phase === 'mulligan',
    choice: after.phase === 'choice', events: events ?? [] }
}

// Calculate the whole transition from the parent, then publish the new
// pointer and both related windows in the same saved match row.
export function appendHead(m: Match, actor: Side | undefined, prior: Prior | undefined, frame: Frame, preference: boolean) {
  const parent = m.head
  const botAction = !!actor && m.seats[actor].owner === 'AI'
  if (native) {
    const step = native<UpdatedHead | null>('append', {
      revision: m.revision, parent, actor, reversible: !!frame.reversible, finished: !!m.winner,
      free: m.freeRewind, puzzle: !!m.puzzle, through: m.puzzleOpeningThrough, botAction,
      previous: m.opponentMove, humanView: actor && prior ? visibleChanges(m, actor, prior, frame, preference) : undefined,
    })
    check(step, 'This recording is incomplete.')
    if (step.free) m.freeRewind = step.free
    else delete m.freeRewind
    if (step.opponent) m.opponentMove = step.opponent
    else delete m.opponentMove
    if (step.through !== null) m.puzzleOpeningThrough = step.through
    m.head = step.head
    return
  }
  if (!actor || !frame.reversible || m.winner) delete m.freeRewind
  else if (m.freeRewind?.by !== actor) m.freeRewind = { by: actor, to: parent }
  if (actor && prior) recordOpponentMove(m, actor, prior, frame, preference)
  m.head = m.revision
  if (m.puzzle && botAction && parent === (m.puzzleOpeningThrough ?? 0)) m.puzzleOpeningThrough = m.head
}
