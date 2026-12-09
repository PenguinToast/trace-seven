import { cards } from '../catalog.ts'
import { central } from '../engine/state.ts'
import type { Action } from '../types.ts'
import type { Context } from './context.ts'
import { counters, type Plan } from './shared.ts'

type Pick = Plan & { action: Action }

function comparable(x: Context, a: Action, b: Action) {
  if (x.v.side === 'runner') {
    if (a.kind !== 'run' || b.kind !== 'run' || a.server === b.server) return false
    if (central(a.server) || central(b.server)) return central(a.server) && central(b.server)
    // Only speculative remotes. Never trade a known prize or an
    // advanced card for another server's unknown contents.
    return [a, b].every(t => x.server(t.server)?.root.every(f => !f.id && !counters(f)))
  }
  if (a.kind !== 'play' || b.kind !== 'play' || !a.server || !b.server) return false
  const type = cards[a.id!]?.type
  return type === 'ice' && cards[b.id!]?.type === 'ice' || type === 'asset' && a.id === b.id
}

// Vary a destination or an ice choice only after a full evaluation.
// Weight ties equally. A 0.35-point gap removes the alternative entirely.
export function varyPlay(x: Context, best: Pick, options: Pick[], roll: number) {
  if (best.install || best.prize || best.score < 2 || best.score > 12) return best
  const picks = [best], weights = [1]
  let total = 1
  for (const pick of options) {
    const a = pick.action
    const weight = 1 - (best.score - pick.score) / 0.35
    if (weight <= 0 || pick.install || pick.prize || !comparable(x, best.action, a)) continue
    // Extra copies in hand must not buy extra chances for one play.
    if (picks.some(p => p.action.id === a.id && p.action.server === a.server)) continue
    picks.push(pick)
    weights.push(weight)
    total += weight
  }
  let draw = roll * total
  for (let i = 0; i < picks.length; i++) {
    draw -= weights[i]
    if (draw < 0) return picks[i]
  }
  return best
}
