import type { Message } from '../engine/messages.ts'
import type { StructuredLog } from '../engine/logMessages.ts'
import { stableJSON } from '../stableJSON.ts'
import { hosting } from '../registry.ts'
import type { MovePlan, RowId, Side, View } from '../types.ts'
import type { PuzzleListing } from './listing.ts'
import { tableInventory } from './setup.ts'
import { puzzleCommand } from './types.ts'
import type { PublishedPuzzle, Puzzle, PuzzleCondition, PuzzleDecision, PuzzleLine, PuzzleMoment, PuzzleMove } from './types.ts'

export type AuthorInput = {
  puzzle: Puzzle & Partial<PuzzleLine> & { alternatives?: PuzzleLine[] }
  mode: 'edit' | 'preview' | 'record'
  // Number of solver moves to rehearse on the selected recording.
  cursor?: number
  moves?: PuzzleMove[]
  line?: number
  // Only the interactive board needs the transcript, not background line checks.
  includeLog?: boolean
  // Stop before this opponent choice, counting from the start of the replay.
  stop?: number
  // Pause for the next unscripted choice after playing the solver action.
  capture?: boolean
  action?: { key: string; plan?: MovePlan<RowId> }
  // Reopen the opponent menu at stop and validate a selection without
  // appending a solver move or changing the recorded reply.
  reply?: { key: string; plan?: MovePlan<RowId> }
  condition?: PuzzleCondition
}
// A small snapshot just before a decision. Regenerated during author replay,
// never saved in a draft or sent to the solving player.
export type AuthorState = {
  turn: number
  active: Side
  runner: number
  corp: number
  card?: string
  caption?: Message
}
export type OpponentStep = {
  after: number
  at: PuzzleMoment
  caption: Message
  rule?: number
  mismatch?: boolean
  state?: AuthorState
}
export type ConditionEvaluation = {
  matches: boolean
  value?: number
  children?: ConditionEvaluation[]
}
export type ReplyOffer = {
  step: OpponentStep
  resumeTiming?: number
  board: View
  selected: string
  options: { key: string; move: PuzzleMove; caption: Message }[]
  preview?: { move: PuzzleMove; caption?: Message }
  evaluation?: ConditionEvaluation
}
export type AuthorResult = {
  view: View
  log?: StructuredLog[]
  solutionVersion?: Puzzle['solutionVersion']
  moves: PuzzleMove[]
  cursor?: number
  validCount: number
  verified: boolean
  steps?: OpponentStep[]
  states?: AuthorState[]
  offer?: ReplyOffer
  error?: Message
}

export function authorLines(p: PublishedPuzzle): PuzzleLine[] {
  const { moves, decisions, replies, preferWhen, defense } = p
  return [{ moves, ...(decisions && { decisions }), ...(replies && { replies }), ...(preferWhen && { preferWhen }),
    ...(defense && { defense }) },
    ...p.alternatives ?? []]
}

// A line can have an opponent opening before its first solver move.
export function hasRecording(line: PuzzleLine) {
  return !!(line.moves.length || line.decisions?.length || line.replies?.length)
}

// Older plans only address one action per click, without an occurrence
// for timing changes or questions during the action.
export function actionRepliesOnly(p: PublishedPuzzle) {
  return !!p.replies?.length || (!!p.alternatives?.length && !p.decisions)
}

export function withLines(p: PublishedPuzzle, [first, ...others]: PuzzleLine[]): PublishedPuzzle {
  const { moves, decisions, replies, preferWhen, defense, alternatives, ...position } = p
  return { ...position, ...first, ...(others.length ? { alternatives: others } : {}) }
}

// The runtime follows the same copy even if it moves to a different slot.
export function momentKey({ position, ...at }: PuzzleMoment) {
  return stableJSON(at.copy ? at : { ...at, position })
}

// A solver fork can reach a previously unscripted choice by a different
// opening. An unconditional move would take that choice away from Architect
// even on the older winning line. One explicit delegation keeps all implicit
// continuations at this fork eligible. Conditions still take precedence.
function preserveArchitect(lines: PuzzleLine[], index: number, insert: number, reviews: AuthorResult[]) {
  const rules = lines[index].decisions!
  const key = momentKey(rules[insert].at)
  const prefix = stableJSON(rules.slice(0, insert))
  const peers = lines.flatMap(({ decisions }, i) =>
    i !== index && decisions && stableJSON(decisions.slice(0, insert)) === prefix ? [i] : [])
  if (peers.some(i => {
    const rule = lines[i].decisions![insert]
    return rule && !rule.move && !rule.when && momentKey(rule.at) === key
  })) return
  for (const i of peers) {
    const decisions = lines[i].decisions!
    if (!reviews[i]?.verified || decisions.length >= 24) continue
    let used = 0
    for (const step of reviews[i].steps ?? []) {
      if (step.rule !== undefined) used = Math.max(used, step.rule + 1)
      else if (used === insert && momentKey(step.at) === key) {
        const preserved = decisions.slice()
        preserved.splice(insert, 0, { at: step.at })
        lines[i] = { ...lines[i], decisions: preserved }
        return
      }
    }
  }
}

// Keep the full original demonstration. The new one shares only its prefix.
// Preserve Architect as an explicit alternative at an unscripted fork.
export function recordReply(p: PublishedPuzzle, index: number, board: AuthorResult,
  decision: PuzzleDecision, fork: boolean, reviews: AuthorResult[] = []) {
  const lines = authorLines(p)
  const original = lines[index]
  const { step, resumeTiming } = board.offer!
  const used = Math.max(-1, ...(board.steps ?? []).map(s => s.rule ?? -1)) + 1
  const existing = step.rule !== undefined && step.rule >= used
  const insert = existing ? step.rule! : used
  const moves = fork ? original.moves.slice(0, step.after) : original.moves
  let modified: PuzzleLine
  if (actionRepliesOnly(p)) {
    const replies = (original.replies ?? []).slice(0, fork ? insert : undefined)
    replies.splice(insert, existing ? 1 : 0, {
      turn: step.at.turn, clicks: step.at.clicks!, move: decision.move!,
    })
    modified = { moves, replies, preferWhen: insert === 0 ? decision.when : original.preferWhen }
  } else {
    const old = original.decisions ?? []
    if (decision.move) {
      const previous = step.rule === undefined ? undefined : old[step.rule]?.move
      const command = puzzleCommand(decision.move)
      // Editing a condition or re-saving the same reply must preserve its timing.
      if (previous && stableJSON(puzzleCommand(previous)) === stableJSON(command))
        decision = { ...decision, move: previous }
      else if (resumeTiming)
        decision = { ...decision, move: { ...command, resumeTiming } }
    }
    const decisions = old.slice(0, fork ? insert : undefined)
    decisions.splice(insert, existing ? 1 : 0, decision)
    if (fork && !existing) {
      const preserved = old.slice()
      const repeat = step.rule === undefined ? undefined : old[step.rule]
      preserved.splice(insert, 0, { at: step.at, ...(repeat && { move: repeat.move, when: repeat.when }) })
      lines[index] = { ...original, decisions: preserved }
    }
    modified = { moves, decisions }
  }
  if (fork) index = lines.length
  else if (original.defense) modified.defense = true
  lines[index] = modified
  if (modified.decisions && decision.move && !decision.when && reviews.length)
    preserveArchitect(lines, index, insert, reviews)
  return { lines, index }
}

export type DraftSummary = {
  id: string
  revision: number
  updated: number
  title: string
  side: Side
  art: string
  publication?: { id: string; key?: string; visibility: 'public' | 'link'; current: boolean }
}

export type PuzzleDraft = DraftSummary & { puzzle: PublishedPuzzle }
export const communityPageSize = 54
export type CommunityPuzzle = PuzzleListing & { author: string; public: boolean }

export { isCommunityPuzzle } from './types.ts'

export const puzzleAuthorLimits = hosting.limits
export function authorCardCounts(p: Puzzle) {
  const { installed, corp, runner } = tableInventory(p)
  let total = corp.length + runner.length + 2 // Include both identities.
  for (const seat of [p.corp, p.runner]) {
    for (const pile of [seat.hand, seat.deck, seat.discard, seat.scored, seat.other]) total += pile?.length ?? 0
  }
  return { installed, total }
}
