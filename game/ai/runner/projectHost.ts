import { cardHints, hosting, icePreview } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import { suppressesHosted } from '../breakDiscounts.ts'
import type { Context } from '../context.ts'
import { activeBreakers } from '../encounters.ts'
import { counters, iceBlank, spec, strength, type InstallChoice } from '../shared.ts'

export function hostOptions(x: Context, f: Face, site?: Server): InstallChoice[] {
  const rezzedOnly = cardHints[f.id!]?.hostRezzedIce
  return (site ? [site] : x.v.servers).flatMap(s => s.ice
    .filter(t => t.rezzed ? iceBlank(t) || !hosting.noHost.includes(t.id!) : !rezzedOnly)
    .map(t => ({ card: t.uid })))
}

// Project one chosen host, before assigning unknown ice. Future counters
// assume no intervening purge or spending. Re-plan from the live counts.
export function projectHost(x: Context, f: Face, choice: InstallChoice, turns: number): Context {
  const site = x.v.servers.find(s => s.ice.some(t => t.uid === choice.card))
  if (!site) return x
  const host = site.ice.find(t => t.uid === choice.card)!
  const virus = cardHints[f.id!]?.virus
  const suppressed: Face['suppressed'] = host.rezzed && suppressesHosted(host)
    ? { source: host.id!, until: 'event' } : undefined
  const count = counters(f, 'virus') + (suppressed ? 0 : turns * (virus?.growth ?? 0))
  const card: Face = { ...f, hostedState: 'installed', suppressed, counters: { ...f.counters, virus: count } }
  const layer = { ...host, hosted: [...host.hosted ?? [], card] }
  const printed = !iceBlank(host)
  if (host.rezzed && !suppressed && virus?.weakensIce &&
      !(printed && icePreview[host.id!]?.cannotLower))
    layer.strength = strength(host) - count
  const remove = host.rezzed && !suppressed && virus?.trashAtZero === 'immediate' &&
    strength(layer) <= 0 && !(printed && cardHints[host.id!]?.untrashable)
  const ice = remove ? site.ice.filter(t => t !== host) : site.ice.map(t => t === host ? layer : t)
  const next = { ...site, ice }
  const v = { ...x.v, servers: x.v.servers.map(s => s === site ? next : s) }
  if (remove) {
    const freed = layer.hosted.reduce((n, t) => n + (t.hostedState === 'held' ? 0 : spec(t)?.memory ?? 0), 0)
    v.runner = { ...v.runner, memory: Math.max(0, (v.runner.memory ?? 0) - freed) }
  }
  return { ...x, v, breakers: activeBreakers(v),
    server: id => id === site.id ? next : x.server(id),
    face: uid => uid === host.uid ? remove ? undefined : layer :
      uid === card.uid ? remove ? undefined : card : x.face(uid) }
}
