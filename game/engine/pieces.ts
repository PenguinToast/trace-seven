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
export function action(kind: string, label: string, p?: Piece, exec?: () => Flow, server?: string): Option {
  return { kind, label, ...(p ? { id: p.id, card: p.uid } : {}), exec, ...(server ? { server } : {}) }
}

// Only the named modifiers on a trashed snapshot remain in force.
export function modifierSources(g: Game, key: string, side?: Side) {
  const list = g.activeCards(side)
  if (g.run?.persistent && duringRun(g))
    for (const p of g.run.persistent)
      if ((!side || p.owner === side) && def(p).persistent?.mod?.includes(key)) list.push(p)
  return list
}
