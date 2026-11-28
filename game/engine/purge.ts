import type { Game, Piece } from './api.ts'
import { def } from './pieces.ts'

const infected = (p: Piece) => p.counters.virus > 0

// Preview the purge itself. Paying its cost and recording it still happen.
export function hasPurgeEffect(g: Game) {
  const reacts = (p: Piece) => {
    const d = def(p)
    return !!d.on?.purge && d.when?.purge?.(g, p) !== false
  }
  return (
    g.rig.some(p => infected(p) || reacts(p)) ||
    g.servers.some(s => s.ice.some(infected) || s.root.some(infected)) ||
    // Cyberdex Sandbox checks the count AFTER the purge is recorded.
    (!g.flags.purges && g.corp.scored.some(reacts))
  )
}
