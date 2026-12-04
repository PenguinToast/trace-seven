import type { Game, Piece } from './api.ts'
import type { VirusRemoval } from '../types.ts'
import { def } from './pieces.ts'

const infected = (p: Piece) => p.counters.virus > 0

export function beforeVirusCashOut(g: Game) {
  return g.active === 'runner' && g.runner.clicks > 0 &&
    g.rig.some(p => p.faceup && !p.marks.muted && p.id === 'fermenter' && p.counters.virus >= 2)
}

export function beforeVirusTrigger(g: Game) {
  return g.active === 'runner' && g.rig.some(p => p.faceup && !p.marks.muted && (
    (p.id === 'tranquilizer' && p.counters.virus >= 2 && p.host?.rezzed) ||
    (p.id === 'the_nihilist' && g.rig.reduce((n, q) => n + (q.counters.virus || 0), 0) >= 2)
  ))
}

// Record the public counters before reactions can trash a host or place
// new counters. A purge of an empty board still fires those reactions.
export function* purge(g: Game, source?: Piece) {
  const removed: VirusRemoval[] = []
  let total = 0
  for (const p of [...g.installed('corp'), ...g.rig]) {
    if (!infected(p)) continue
    const amount = p.counters.virus
    removed.push({ uid: p.uid, amount })
    total += amount
    p.counters.virus = 0
  }
  const what = total ? total + (total === 1 ? ' virus counter' : ' virus counters') : 'virus counters'
  g.report({ kind: 'purge', side: 'corp', removed }, 'Corp purges ' + what + (source ? ' · ' + source.card.title : ''))
  yield* g.emit('purge')
}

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
