import type { Action, Face, View } from '../../types.ts'

// The projection nests installed trojans on ice. A card held under another
// card is outside the installed play area and won't be affected by a purge.
export function virusCount(v: Pick<View, 'rig' | 'servers' | 'runner' | 'corp'>) {
  function count(faces: Face[]): number {
    let total = 0
    for (const face of faces) {
      if (face.hostedState === 'held') continue
      total += face.counters?.virus ?? 0
      if (face.hosted) total += count(face.hosted)
    }
    return total
  }
  const identities = count([v.runner.identity, v.corp.identity])
  return v.servers.reduce((n, s) => n + count(s.ice) + count(s.root), identities + count(v.rig))
}

export function basicOffers(v: View, actions: Action[]) {
  const credit = actions.find(a => a.kind === 'credit')
  const draw = actions.find(a => a.kind === 'draw')
  const runner = v.side === 'runner'
  const count = runner ? v.runner.tags ?? 0 : virusCount(v)
  const third = actions.find(a => runner ? a.kind === 'remove-tag' : a.kind === 'purge' && !a.emptyPurge)
  // Some printed effects trigger even when there are zero virus counters.
  return { credit, draw, third, count, showThird: count > 0 || !!third }
}
