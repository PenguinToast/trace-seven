import * as L from './logMessages.ts'
import type { Game, Piece } from './api.ts'
import type { VirusRemoval } from '../types.ts'
import { def, isHostedCondition } from './pieces.ts'

const infected = (p: Piece) => p.counters.virus > 0

function virusThreat(g: Game, window: 'response' | 'start-window') {
  return g.active === 'runner' && g.rig.some(p => p.faceup && def(p).purgeBefore?.[window]?.(g, p))
}

export function beforeVirusCashOut(g: Game) {
  return g.runner.clicks > 0 && virusThreat(g, 'response')
}

export function beforeVirusTrigger(g: Game) {
  return virusThreat(g, 'start-window')
}

// Record the public counters before reactions can trash a host or place
// new counters. A purge of an empty board still fires those reactions.
function clearViruses(cards: Piece[]) {
  const removed: VirusRemoval[] = []
  let total = 0
  for (const p of cards) {
    if (!infected(p)) continue
    const amount = p.counters.virus - (p.host?.faceup && def(p.host).protectsVirus ? 1 : 0)
    if (!amount) continue
    removed.push({ uid: p.uid, amount })
    total += amount
    p.counters.virus -= amount
  }
  return { removed, total }
}

export function* purge(g: Game, source?: Piece) {
  // CR 10.1.2 includes counters hosted on identities outside the rig.
  const { removed, total } = clearViruses([...g.installed('corp'), ...g.rig, g.corp.identity, g.runner.identity])
  const effect = total ? L.text('Corp purges {counter}', { counter: L.counter(total, 'virus') }) : L.msg('Corp purges virus counters')
  g.report({ kind: 'purge', side: 'corp', removed }, L.corp(effect, source && L.card(source)))
  g.flags.purgedCounters = total
  return yield* g.emit('purge')
}

// Preview the purge itself. Paying its cost and recording it still happen.
export function hasPurgeEffect(g: Game) {
  const reacts = (p: Piece) => {
    const d = def(p)
    return !!d.on?.purge && d.when?.purge?.(g, p) !== false
  }
  const condition = (p: Piece) => isHostedCondition(p) && reacts(p)
  return (
    infected(g.runner.identity) || infected(g.corp.identity) ||
    g.rig.some(p => infected(p) || reacts(p)) ||
    g.servers.some(s => s.ice.some(infected) || s.root.some(infected)) ||
    g.timingVersion >= 12 && (g.runner.other.some(condition) || g.corp.other.some(condition)) ||
    // Cyberdex Sandbox checks the count AFTER the purge is recorded.
    (!g.flags.purges && g.corp.scored.some(reacts))
  )
}

// Shared counters still belong to one physical card. Purges and effects
// counting counters anywhere therefore continue to see each exactly once.
export function sharedVirusPool(g: Game, p: Piece) {
  return p.zone === 'installed' && p.card.type === 'program' && g.subtype(p, 'virus')
    ? g.rig.find(t => t !== p && t.faceup && def(t).sharesViruses && t.counters.virus > 0)
    : undefined
}
export const viruses = (g: Game, p: Piece) => (p.counters.virus || 0) + (sharedVirusPool(g, p)?.counters.virus || 0)
