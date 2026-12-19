import { cardHints } from '../../registry.ts'
import type { Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { quote } from '../resources.ts'
import type { Budget, Move } from '../search.ts'
import { counters, spec } from '../shared.ts'
import { traceBoostNeeded } from '../trace.ts'
import type { Progress } from './scoreSteps.ts'

// Use the same targets in the search and the two real prompts.
export function replayTags(scored: Face[]) {
  const value = (f: Face) => f.suppressed ? 0 : cardHints[f.id!]?.giveTags?.base ?? 0
  const target = scored.filter(f => value(f)).sort((a, b) => value(b) - value(a))[0]
  const cost = (f: Face) => (spec(f).points ?? 0) + counters(f, 'agenda') +
    Number(!!cardHints[f.id!]?.directDamage) + Number(!!cardHints[f.id!]?.scoredMeatBonus)
  const sacrifice = scored.filter(f => f !== target && !cardHints[f.id!]?.noForfeit)
    .sort((a, b) => cost(a) - cost(b))[0]
  return { target, sacrifice, effect: target ? cardHints[target.id!]?.giveTags : undefined }
}

// Equivalent power counters can be spent in order instead of
// exploring every permutation of the same free tags.
export function tagSteps<State extends Budget & Progress>(x: Context): Move<State>[] {
  const moves: Move<State>[] = []
  for (const action of x.v.actions) {
    const h = cardHints[action.id!]?.giveTags
    if (!h?.power || action.kind !== 'ability' || action.secondary) continue
    const stock = counters(x.face(action.card), 'power')
    for (let i = 0; i < stock && moves.length < 8; i++) {
      const index = moves.length
      moves.push({ label: action.id!, action, step(s) {
        if (s.next || (s.powerSpent ?? 0) !== index) return
        return { ...s, tags: s.tags + h.base, powerSpent: index + 1 }
      } })
    }
  }

  // Count only guaranteed tags. A run or steal condition needs a live
  // offer. Budget each side's recurring trace credits at most once.
  const { corp: c, runner: r } = x.v
  for (const f of c.hand) {
    const hint = cardHints[f.id!]
    const give = hint?.giveTags
    const tags = give?.base ?? Number((hint?.avoidSuccessTag ?? 0) > r.credits)
    if (!tags || spec(f).type !== 'operation' || spec(f).subtypes.includes('terminal')) continue
    const { action, clicks, cost } = quote(x, f)
    if (!action && (!give?.requiresTag || r.tags)) continue
    const trace = give?.trace
    const price = cost + (trace === undefined ? 0 : traceBoostNeeded(x.v, trace))
    moves.push({ source: f.uid, label: f.id!, action, step(s) {
      if (s.next || give?.requiresTag && !s.tags || trace !== undefined && s.traced) return
      return { ...s, tags: s.tags + tags, clicks: s.clicks - clicks, credits: s.credits - price,
        grip: s.grip - 1, traced: s.traced || trace !== undefined }
    } })
  }
  return moves
}
