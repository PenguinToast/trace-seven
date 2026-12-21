import type { Action } from '../../types.ts'
import { stepPenalty, type Proof } from '../replySearch.ts'
import { replyUpperBound } from '../replyUpperBound.ts'
import { closeRun, type Boundary } from './boundary.ts'
import { winningValue, type BreachValue } from './breachGoals.ts'
import type { Step } from './itinerary.ts'
import type { Edge, Position } from './runSequence.ts'

// What does reaching each possible exit cost, before any rewards
// from accessing a card? Include affordable attacks on known cards.
export function costOfFinishing(exits: { b: Boundary; paid?: BreachValue }[]) {
  const jack = exits.find(({ b }) => b.kind === 'jack')
  if (!jack) return
  const forward = exits.filter(({ b }) => b.kind !== 'jack')
  if (!forward.length) return
  const safe = forward.filter(({ paid }) => !paid || paid.safe || paid.unresolved)
  if (!safe.length) return 'survival'
  const leave = closeRun(jack.b)?.v.runner
  if (leave && safe.every(({ b, paid }) => {
    const stay = closeRun(b)?.v.runner
    return paid?.win !== 1 && stay && (
      stay.credits < leave.credits || stay.clicks < leave.clicks || stay.handSize < leave.handSize ||
      stay.hand.length - (paid?.publicDamage ?? 0) < leave.hand.length ||
      (stay.tags ?? 0) > (leave.tags ?? 0))
  })) return 'resources'
}

// If we left for a particular set of attacks, could finishing this
// access still pay for those attacks? We can stop early or choose among
// them after a reveal. Keep the proposed order of visits.
function followups(plan: Proof<Step>) {
  const labels = new Map<number, Set<string>>(), seen = new Set<Proof<Step>>()
  function visit(p: Proof<Step>) {
    if (seen.has(p)) return
    seen.add(p)
    const n = p.move.afterVisit
    if (n !== undefined) {
      let set = labels.get(n)
      if (!set) labels.set(n, set = new Set())
      set.add(p.move.label)
    }
    p.replies.forEach(visit)
  }
  visit(plan)
  return labels
}

// Normally we only back up a price after handling every outcome. If
// even one possible card is unpriced, the search could assign value
// to the second run after jacking out and miss it entirely after
// continuing. Give such outcomes a win here. Only change a Continue
// into a speculative Jack if leaving still beats that estimate.
export function exitComparison(root: Position, key: (t: Position) => string | undefined, edges: (t: Position) => Edge[]) {
  return (leaving: Proof<Step>, stay: Action, visits: number) => {
    const labels = followups(leaving)
    function* moves(t: Position) {
      for (const edge of edges(t)) {
        const { offer, label, afterVisit } = edge.move
        if (t === root && offer?.action !== stay) continue
        if (edge.needs && edge.needs > visits) continue
        if (afterVisit !== undefined && !labels.get(afterVisit)?.has(label)) continue
        yield edge
      }
    }
    // Allow a stop worth at least zero even when a missed attack
    // would cost us the game.
    const cutoff = leaving.value - stepPenalty
    return replyUpperBound(root, { key, moves, limit: 768, ceiling: winningValue, fallback: () => 0, cutoff }) < cutoff
  }
}
