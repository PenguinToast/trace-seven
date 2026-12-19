import type { Context } from './context.ts'
import { supports } from './encounters.ts'
import { counters, isAgenda, plan, type Pick, remote, spec } from './shared.ts'

// Escher and Mandatory Seed Replacement allow arbitrarily many swaps.
// Minimize (Runner) or maximize (Corp) the sum of priority × difficulty
// across all positions. Use printed strength and types so moving an ice
// to a different server cannot reverse the ranking on the next picker.
export function repeatableSwap(x: Context): Pick | undefined {
  const { focus, actions, side, servers } = x.v
  if (!focus || (focus.id !== 'escher' && focus.id !== 'mandatory_seed_replacement' &&
      focus.uid !== x.m.swapIce)) return
  const done = actions.find(a => a.mode === 'decline')
  if (!done || !actions.some(a => a.kind === 'select')) return
  const offers = new Map(actions.filter(a => a.card).map(a => [a.card!, a]))
  const slots = servers.flatMap(s => {
    const priority = s.root.some(t => isAgenda(t) || !t.id && counters(t)) ? 4 :
      s.id === 'rd' ? 3 : s.id === 'hq' ? 2 : remote(s) ? 1 : 0
    return s.ice.map(t => ({
      action: offers.get(t.uid), priority,
      difficulty: !t.id ? 4 : (spec(t).strength ?? 0) +
        (x.breakers.some(b => supports(b.id!, { id: t.id, uid: t.uid })) ? 0 : 6),
    }))
  })
  // On the second picker only the first selected ice is absent.
  const picked = slots.filter(t => !t.action)
  let best: Pick = { action: done, ...plan(0, 'Finish the selection.') }
  if (picked.length > 1) return best
  for (const a of slots) {
    if (!a.action) continue
    for (const b of picked.length ? picked : slots) {
      const gain = (a.priority - b.priority) * (a.difficulty - b.difficulty) * (side === 'runner' ? 1 : -1)
      if (gain > best.score) best = { action: a.action, ...plan(gain, 'Use the optional effect this card offers.') }
    }
  }
  return best
}
