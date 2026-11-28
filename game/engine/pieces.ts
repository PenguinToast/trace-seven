import type { Side } from '../types.ts'
import { duringRun, type Game, registry, type Piece, type Definition, type Option, type Flow } from './api.ts'

export const def = (p: Piece): Definition => {
  const d = registry[p.id]
  if (p.marks.muted) return {}
  if (p.host?.rezzed && !d.suppressHost && def(p.host).suppressHosted) return {}
  if (p.marks.suppressHost > 0) return { subs: d.printedSubs ?? d.subs }
  return d
}
export const sub = (p: Piece, t: string) => p.card.subtypes.includes(t)
export const title = (p: Piece) => p.card.title
export function accessOrigin(p: Piece) {
  if (p.zone === 'installed') return p.server
  if (p.zone === 'hand') return 'hq'
  if (p.zone === 'deck' || p.marks.setAsideRD) return 'rd'
  if (p.zone === 'discard') return 'archives'
}
export function action(kind: string, label: string, p?: Piece, exec?: () => Flow, server?: string): Option {
  return { kind, label, ...(p ? { id: p.id, card: p.uid } : {}), exec, ...(server ? { server } : {}) }
}

// Use words in instructions and the match log. Compact quotes use the credit symbol.
export function creditText(n: number, type?: 'stealth') {
  return n + (type ? ' stealth' : '') + (n === 1 ? ' credit' : ' credits')
}

// Build the label and its machine-readable quote from a single price.
// The actual payment belongs to the resolving effect.
export function priced(option: Option, cost: number | null) {
  option.creditCost = cost
  option.label += ' · ' + (cost ?? 'X') + '₡'
  return option
}

// Only the named modifiers on a trashed snapshot remain in force.
export function modifierSources(g: Game, key: string, side?: Side) {
  const list = g.activeCards(side)
  if (g.run?.persistent && duringRun(g))
    for (const p of g.run.persistent)
      if ((!side || p.owner === side) && def(p).persistent?.mod?.includes(key)) list.push(p)
  return list
}
