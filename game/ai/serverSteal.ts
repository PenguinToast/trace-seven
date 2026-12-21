import { cardHints } from '../registry.ts'
import { cards } from '../catalog.ts'
import type { Context } from './context.ts'
import type { Face, Server } from '../types.ts'

export function hasServerStealTax(id: string) {
  const h = cardHints[id]
  return !!(h?.serverSteal || h?.stealRequiresCopy || h?.localGripFee)
}

// Price known defenses against the bank left at access. This is a
// conservative quote: several upgrades may compete for the same money.
// Never put these hypothetical rezzes back in the seat's observations.
export function readyUpgrades(s: Server, x: Context, bank = x.v.corp.credits, taxesOnly = false): Server {
  const live = (f: Face) => {
    const id = f.id ?? f.seenId
    return id && !f.rezzed && !f.suppressed && cards[id]?.type === 'upgrade' && (!taxesOnly || hasServerStealTax(id)) &&
      ((cards[id].cost ?? 0) <= bank || x.server(s.id)?.root.some(g => g.uid === f.uid && g.rezzed))
  }
  return s.root.some(live)
    ? { ...s, root: s.root.map(f => live(f) ? { ...f, id: f.id ?? f.seenId, rezzed: true } : f) } : s
}

// By access time a trace has resolved and trashing a persistent
// tax cannot lower this breach's price. Save the steal payment first.
export function deferAccess(f: Face) {
  const id = f.id ?? f.seenId
  if (!id) return false
  const h = cardHints[id]
  return h?.restrictAccessTrace !== undefined || !!h?.persistentTrash && hasServerStealTax(id)
}

type Tax = 'credits' | 'clicks' | 'net' | 'grip' | 'copy'

function amount(id: string, kind: Tax) {
  const h = cardHints[id]
  if (kind === 'copy') return Number(!!h?.stealRequiresCopy)
  if (kind === 'grip') return h?.localGripFee ?? 0
  return h?.serverSteal?.[kind] ?? 0
}

// The same cost applies to installed agendas and the associated
// central pile. Only lingering abilities apply after an access trash.
export function serverStealTax(site: Server | undefined, kind: Tax) {
  if (!site) return 0
  let total = 0
  for (const f of site.root)
    if (f.rezzed && !f.suppressed) total += amount(f.id ?? f.seenId!, kind)
  if (site.persistentUpgrades) for (const id of site.persistentUpgrades) total += amount(id, kind)
  return total
}
