import { stepPenalty, type ReplyMove } from './replySearch.ts'

/** Optimistic value over the supplied moves. Unlike a complete proof,
 * a bound can rule out a move after seeing just one strong defense.
 * Unexplored player choices and missing chance mass retain the ceiling. */
export function replyUpperBound<S, A>(start: S, spec: {
  key: (state: S) => string | undefined
  moves: (state: S) => Iterable<ReplyMove<S, A>>
  fallback: (state: S) => number
  /** Finite upper bound on all terminal and fallback values. */
  ceiling: number
  limit: number
  /** Return the ceiling if a root option already reaches this threshold. */
  cutoff?: number
}): number {
  const { ceiling } = spec
  if (!Number.isFinite(ceiling) || !Number.isFinite(spec.limit)) throw RangeError('A bounded search needs finite limits')
  const seen = new Map<string, number>()
  let left = spec.limit

  function visit(state: S | undefined, depth: number): number {
    if (state === undefined || depth >= 64) return ceiling
    const key = spec.key(state)
    if (key !== undefined) {
      const bound = seen.get(key)
      if (bound !== undefined) return bound
      // A cycle may improve on a stopping value. Treat the pending
      // node optimistically until its other choices have been priced.
      seen.set(key, ceiling)
    }
    if (left <= 0) return ceiling
    const cutoff = depth ? ceiling : Math.min(spec.cutoff ?? ceiling, ceiling)
    let best = spec.fallback(state)
    if (best >= cutoff) return ceiling
    // List this player's alternatives before spending the remaining
    // work on replies. Otherwise exhausting it inside the only move
    // would also discard the bound from replies we already priced.
    const pending: ReplyMove<S, A>[] = []
    for (const edge of spec.moves(state)) {
      if (left <= 0) return ceiling
      left--
      if ('value' in edge) best = Math.max(best, edge.value)
      else pending.push(edge)
      if (best >= cutoff) return ceiling
    }
    for (const edge of pending) {
      if (best >= ceiling - stepPenalty) break
      let price = ceiling
      if (left > 0 && 'observations' in edge) {
        let any = false
        for (const child of edge.observations()) {
          left--
          any = true
          price = Math.min(price, visit(child, depth + 1))
          if (price - stepPenalty <= best || left <= 0) break
        }
        if (!any) price = -Infinity
      } else if (left > 0 && 'chance' in edge) {
        let mass = 0, sum = 0, n = 0
        for (const { state: child, probability: p } of edge.chance()) {
          left--
          n++
          if (!(p >= 0 && p <= 1)) { mass = Infinity; break }
          if (p) {
            mass += p
            sum += p * visit(child, depth + 1)
          }
          if (left <= 0) break
        }
        if (!n) price = -Infinity
        else if (mass <= 1 + Number.EPSILON * n)
          price = mass >= 1 ? sum / mass : sum + (1 - mass) * ceiling
      }
      best = Math.max(best, price - stepPenalty)
      if (best >= cutoff) return ceiling
    }
    if (key !== undefined) seen.set(key, best)
    return best
  }
  return visit(start, 0)
}
