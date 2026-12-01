/** Shortlist legal first actions. The ordinary pilot always occupies slot zero. */
import { cards } from '../../catalog.ts'
import type { Action, View } from '../../types.ts'
import type { Context } from '../context.ts'

function priority(v: View, a: Action) {
  const s = v.servers.find(t => t.id === a.server)
  if (!s) return -1
  if (s.root.some(f => f.id && cards[f.id].type === 'agenda')) return 7
  if (s.root.some(f => (f.counters?.advancement ?? 0) > 0 && !f.id)) return 6
  if (s.id === 'rd' || (s.id === 'hq' && v.corp.hand.length)) return 4
  if (s.root.some(f => !f.id)) return 3
  return 0
}

export function candidates(x: Context, first: Action, scores: Map<string, number>, width: number) {
  const score = (a: Action) => scores.get(a.key) ?? -100
  if (first.kind === 'score') return [first]
  if (x.v.side === 'corp') {
    const extra = x.v.actions.filter(a => a.key !== first.key && ['play', 'advance', 'draw', 'credit', 'rez', 'ability'].includes(a.kind) &&
      !a.secondary && !a.dynamic && !a.playWarning && score(a) > -50)
      .sort((a, b) => score(b) - score(a))
    return [first, ...extra.slice(0, width - 1)]
  }
  const offered = x.v.actions.filter(a => ['run', 'play', 'credit', 'draw', 'ability', 'remove-tag'].includes(a.kind) &&
    !a.secondary && !a.dynamic && !a.playWarning && score(a) > -50)
  const ranked = [...offered].sort((a, b) => score(b) - score(a))
  const run = offered.filter(a => a.kind === 'run')
    .sort((a, b) => priority(x.v, b) - priority(x.v, a) || score(b) - score(a))
  const result = [first]
  function add(a?: Action) {
    if (!a || result.length >= width || result.some(t => t.kind === a.kind && t.server === a.server && t.id === a.id && t.abilityMode === a.abilityMode)) return
    result.push(a)
  }
  add(run[0])
  add(ranked.find(a => a.kind !== 'run' && a.key !== first.key))
  for (const a of ranked) add(a)
  return result
}
