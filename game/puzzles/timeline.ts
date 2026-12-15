import { stableJSON } from '../stableJSON.ts'
import { actionRepliesOnly, authorLines, momentKey, type AuthorResult, type AuthorState, type OpponentStep } from './author.ts'
import type { PublishedPuzzle, PuzzleCondition, PuzzleDecision, PuzzleLine, PuzzleMove, PuzzleReply } from './types.ts'

// "after" uses the recorder's solver cursor. Multiple opponent offers
// can share a cursor, so keep their original stop indices for seeking.
export type TimelineStep = {
  after: number
  repliesBefore: number
  state?: AuthorState
} & (
  | { kind: 'solver'; move: PuzzleMove }
  | { kind: 'opponent'; stop: number; step: OpponentStep; pending?: true
      decision?: PuzzleDecision; legacy?: PuzzleReply; preferWhen?: PuzzleCondition }
)

export function timeline(line: PuzzleLine, result?: AuthorResult): TimelineStep[] {
  const steps: TimelineStep[] = []
  const offers = [...result?.steps ?? []]
  if (result?.offer) offers.push(result.offer.step)
  let stop = 0, repliesBefore = 0
  for (let after = 0; after <= line.moves.length; after++) {
    if (after) steps.push({
      kind: 'solver', after, repliesBefore, move: line.moves[after - 1], state: result?.states?.[after - 1],
    })
    while (offers[stop]?.after === after) {
      const step = offers[stop], index = step.rule
      const pending = step === result?.offer?.step
      steps.push({
        kind: 'opponent', after, repliesBefore, stop, step, state: step.state, ...(pending && { pending: true }),
        decision: index === undefined ? undefined : line.decisions?.[index],
        legacy: index === undefined ? undefined : line.replies?.[index],
        preferWhen: index === 0 ? line.preferWhen : undefined,
      })
      if (!pending && index !== undefined) repliesBefore = Math.max(repliesBefore, index + 1)
      stop++
    }
  }
  return steps
}

function alignmentKey(row: TimelineStep) {
  if (row.kind === 'solver') {
    // A resumed older recording can change timing versions at this action.
    // Align it for comparison without folding it into the shared opening.
    const { resumeTiming, ...move } = row.move
    return stableJSON([row.state?.turn, row.state?.active, move])
  }
  return momentKey(row.step.at)
}

// Preserve both timelines' order and object identities. Pair opponent offers
// first, regardless of their outcome or the number of intervening moves.
// Then maximize identical solver moves in the gaps. A line is bounded by the
// recorder's 400-decision limit, so a small matrix suffices even for two wins.
export function alignTimeline(left: TimelineStep[], right: TimelineStep[]) {
  let start = 0
  while (left[start] && right[start] && stableJSON(left[start]) === stableJSON(right[start])) start++
  const a = left.slice(start), b = right.slice(start)
  const ak = a.map(alignmentKey), bk = b.map(alignmentKey)
  const score = Array.from({ length: a.length + 1 }, () => new Uint32Array(b.length + 1))
  const weight = (i: number) => a[i].kind === 'opponent' ? a.length + 1 : 1
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) {
      const paired = ak[i] === bk[j] ? weight(i) + score[i + 1][j + 1] : 0
      score[i][j] = Math.max(paired, score[i + 1][j], score[i][j + 1])
    }
  }
  const rows: [TimelineStep | undefined, TimelineStep | undefined][] = []
  let i = 0, j = 0
  while (i < a.length || j < b.length) {
    const same = a[i] && b[j] && ak[i] === bk[j] && score[i][j] === weight(i) + score[i + 1][j + 1]
    // Show alternate solver choices side by side if doing so loses no match.
    const alternate = a[i]?.kind === 'solver' && b[j]?.kind === 'solver' &&
      a[i].state?.turn === b[j].state?.turn && a[i].state?.active === b[j].state?.active &&
      score[i][j] === score[i + 1][j + 1]
    if (same || alternate)
      rows.push([a[i++], b[j++]])
    else if (a[i] && (!b[j] || score[i + 1][j] >= score[i][j + 1])) rows.push([a[i++], undefined])
    else rows.push([undefined, b[j++]])
  }
  return { shared: left.slice(0, start), rows }
}

// Leave the old recording intact. Only replies already played at this
// point belong in the new line, even if a rule fired several times.
export function branchBefore(p: PublishedPuzzle, index: number, step?: TimelineStep) {
  const lines = authorLines(p)
  const from = lines[index]
  const moves = from.moves.slice(0, step ? step.after - Number(step.kind === 'solver') : 0)
  const count = step?.repliesBefore ?? 0
  if (actionRepliesOnly(p)) {
    lines.push({ moves, replies: (from.replies ?? []).slice(0, count),
      ...(count && from.preferWhen && { preferWhen: from.preferWhen }) })
  } else {
    // Explicit empty lists distinguish unscripted solver forks from the
    // original action-plan format, which requires a common first reply.
    if (!from.decisions) lines[index] = { moves: from.moves, decisions: [], ...(from.defense && { defense: true }) }
    lines.push({ moves, decisions: (from.decisions ?? []).slice(0, count) })
  }
  return { lines, index: lines.length - 1 }
}
