import type { Message } from '../engine/messages.ts'
import type { BoardPlan } from '../protocol.ts'
import type { Side, View } from '../types.ts'
import type { PuzzleListing } from './listing.ts'
import type { PublishedPuzzle, Puzzle, PuzzleDecision, PuzzleLine, PuzzleMoment, PuzzleMove } from './types.ts'

export type AuthorInput = {
  puzzle: Puzzle & Partial<PuzzleLine> & { alternatives?: PuzzleLine[] }
  mode: 'edit' | 'preview' | 'record'
  moves?: PuzzleMove[]
  line?: number
  // Stop before this opponent choice, counting from the start of the replay.
  stop?: number
  // Pause for the next unscripted choice after playing the solver action.
  capture?: boolean
  action?: { key: string; plan?: BoardPlan }
}
export type OpponentStep = {
  after: number
  at: PuzzleMoment
  caption: Message
  rule?: number
  mismatch?: boolean
}
export type ReplyOffer = {
  step: OpponentStep
  board: View
  selected: string
  options: { key: string; move: PuzzleMove; caption: Message }[]
}
export type AuthorResult = {
  view: View
  solutionVersion?: Puzzle['solutionVersion']
  moves: PuzzleMove[]
  validCount: number
  verified: boolean
  steps?: OpponentStep[]
  offer?: ReplyOffer
  error?: Message
}

export function authorLines(p: PublishedPuzzle): PuzzleLine[] {
  const { moves, decisions, replies, preferWhen } = p
  return [{ moves, ...(decisions && { decisions }), ...(replies && { replies }), ...(preferWhen && { preferWhen }) },
    ...p.alternatives ?? []]
}

export function withLines(p: PublishedPuzzle, [first, ...others]: PuzzleLine[]): PublishedPuzzle {
  const { moves, decisions, replies, preferWhen, alternatives, ...position } = p
  return { ...position, ...first, ...(others.length ? { alternatives: others } : {}) }
}

// Keep the full original demonstration. The new one shares only its prefix.
// Preserve Architect as an explicit alternative at an unscripted fork.
export function recordReply(p: PublishedPuzzle, index: number, board: AuthorResult, decision: PuzzleDecision, fork: boolean) {
  const lines = authorLines(p)
  const original = lines[index]
  const { step } = board.offer!
  const used = Math.max(-1, ...(board.steps ?? []).map(s => s.rule ?? -1)) + 1
  const existing = step.rule !== undefined && step.rule >= used
  const insert = existing ? step.rule! : used
  const moves = fork ? original.moves.slice(0, step.after) : original.moves
  let modified: PuzzleLine
  if (lines.some(l => l.replies?.length) || lines.length > 1 && !p.decisions) {
    const replies = (original.replies ?? []).slice(0, fork ? insert : undefined)
    replies.splice(insert, existing ? 1 : 0, {
      turn: step.at.turn, clicks: step.at.clicks!, move: decision.move!,
    })
    modified = { moves, replies, preferWhen: insert === 0 ? decision.when : original.preferWhen }
  } else {
    const old = original.decisions ?? []
    const decisions = old.slice(0, fork ? insert : undefined)
    decisions.splice(insert, existing ? 1 : 0, decision)
    if (fork && !existing) {
      const preserved = old.slice()
      const repeat = step.rule === undefined ? undefined : old[step.rule]
      preserved.splice(insert, 0, { at: step.at, ...(repeat && { move: repeat.move, when: repeat.when }) })
      lines[index] = { moves: original.moves, decisions: preserved }
    }
    modified = { moves, decisions }
  }
  if (fork) index = lines.length
  lines[index] = modified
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
export type CommunityPuzzle = PuzzleListing & { author: string }

export function isCommunityPuzzle(id: string) {
  return /^user-[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(id)
}

export const puzzleAuthorLimits = { total: 200, installed: 50 } as const
export function authorCardCounts(p: Puzzle) {
  let installed = p.rig?.length ?? 0
  for (const site of p.servers ?? []) installed += (site.ice?.length ?? 0) + (site.root?.length ?? 0)
  let total = installed + 2 // Include both identities.
  for (const seat of [p.corp, p.runner]) {
    for (const pile of [seat.hand, seat.deck, seat.discard, seat.scored]) total += pile?.length ?? 0
  }
  return { installed, total }
}
