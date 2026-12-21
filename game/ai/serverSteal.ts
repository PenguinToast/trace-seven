import { cardHints } from '../registry.ts'
import { cards } from '../catalog.ts'
import type { Context } from './context.ts'
import type { Face, Server } from '../types.ts'

export function hasServerStealTax(id: string) {
  const h = cardHints[id]
  return !!(h?.serverSteal || h?.stealRequiresCopy || h?.localGripFee)
}

function knownDefense(f: Face) {
  const id = f.id ?? f.seenId
  if (!id || f.rezzed || f.suppressed || cards[id]?.type !== 'upgrade') return false
  const h = cardHints[id]
  return h?.restrictAccessTrace !== undefined || hasServerStealTax(id) ||
    !!(h?.rootTrace || h?.rootRezDiscount || h?.rootTrash || h?.rootAssetTrash)
}

export const hasRootRezzes = (s: Server) => s.root.some(knownDefense)

export type RootRez = { site: Server; bank: number }

// Only public prints. A decision not to rez preserves the money for a
// trace or the next run. Apply discounts first, so a subset is quoted at
// its cheapest legal price regardless of the order of cards in the root.
export function rootRezzes(x: Context, s: Server, bank: number): RootRez[] | undefined {
  const replies = [{ site: s, bank }]
  const discount = (f: Face) => cardHints[(f.id ?? f.seenId)!]?.rootRezDiscount ?? 0
  for (const f of s.root.filter(knownDefense).sort((a, b) => discount(b) - discount(a))) {
    const id = (f.id ?? f.seenId)!, rule = cards[id]
    // Replacing a live unique elsewhere moves the defense. Leave that
    // board change unresolved rather than projecting two active copies.
    const elsewhere = rule.unique && x.v.servers.some(t => t.id !== s.id && t.root.some(g => g.rezzed && g.id === id))
    for (let i = replies.length - 1; i >= 0; i--) {
      const prev = replies[i], root = prev.site.root
      if (rule.unique && root.some(g => g.id === id && g.rezzed)) continue
      const rebate = root.reduce((n, g) => n + (g.rezzed && !g.suppressed ? discount(g) : 0), 0)
      const left = prev.bank - Math.max(0, (rule.cost ?? 0) - rebate)
      if (left < 0) continue
      if (elsewhere || replies.length >= 32) return
      const live = { ...f, id, rezzed: true, facedown: false }
      replies.push({ site: { ...s, root: root.map(g => g === f ? live : g) }, bank: left })
    }
  }
  return replies
}

// By access time a trace has resolved and trashing a persistent
// tax cannot lower this breach's price. Save the steal payment first.
export function deferAccess(f: Face) {
  const id = f.id ?? f.seenId
  if (!id) return false
  const h = cardHints[id]
  return h?.restrictAccessTrace !== undefined || !!h?.persistentTrash && hasServerStealTax(id)
}

// Strip the defenses that make the next steal cheaper first. Keep
// the public installation order for ties, independent of menu order.
export function deferredRoots(root: Face[]) {
  function netCost(f: Face) {
    const id = f.id ?? f.seenId!
    return (cards[id]?.trash ?? Infinity) - (cardHints[id]?.serverSteal?.credits ?? 0)
  }
  return root.filter(deferAccess).sort((a, b) => netCost(a) - netCost(b))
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
