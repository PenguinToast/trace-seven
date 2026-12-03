import { overdrive } from './heist/overdrive.ts'

// A slot normally identifies one catalog card. A style can also span
// alternate faces or a family of cards that transform into each other.
// Only registry IDs travel in a profile. Artwork never enters a deck.
export type CardStyle = {
  id: string
  name: string
  slot: string
  prints: { card: string; face?: number; art: string; motion?: string }[]
}
export type CardStyles = { unlocked: string[]; equipped: string[] }
export const emptyCardStyles: CardStyles = { unlocked: [], equipped: [] }
const styles = [...overdrive]
export const styleCatalog = new Map(styles.map(style => [style.id, style]))
export const styleArtPaths = styles.flatMap(style =>
  style.prints.flatMap(({ art, motion }) => motion ? [art, motion] : [art]))

function bySlot(ids: string[]) {
  return new Map(ids.map(id => [styleCatalog.get(id)!.slot, id]))
}

export function validCardStyles(value: unknown): value is CardStyles {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false
  const { unlocked, equipped } = value as CardStyles
  return Object.keys(value).length === 2 && Array.isArray(unlocked) && Array.isArray(equipped) &&
    unlocked.length <= styleCatalog.size && equipped.length <= unlocked.length &&
    unlocked.every(id => styleCatalog.has(id)) && new Set(unlocked).size === unlocked.length &&
    equipped.every(id => unlocked.includes(id)) && bySlot(equipped).size === equipped.length
}

export function grantStyles(current: CardStyles, ids: string[]): CardStyles {
  const unlocked = [...new Set([...current.unlocked, ...ids.filter(id => styleCatalog.has(id))])]
  return unlocked.length === current.unlocked.length ? current : { ...current, unlocked }
}

export function equipStyles(current: CardStyles, ids: string[], active: boolean): CardStyles {
  const equipped = bySlot(current.equipped)
  for (const id of ids) {
    const style = styleCatalog.get(id)
    if (!style || !current.unlocked.includes(id)) continue
    if (active) equipped.set(style.slot, id)
    else if (equipped.get(style.slot) === id) equipped.delete(style.slot)
  }
  return { ...current, equipped: [...equipped.values()] }
}

// Concurrent wins accumulate. Apply this device's edits (including
// returning a card to its original printing) over the other device's.
export function mergeStyles(base: CardStyles, local: CardStyles, remote: CardStyles): CardStyles {
  const before = bySlot(base.equipped), here = bySlot(local.equipped), result = bySlot(remote.equipped)
  for (const slot of before.keys()) if (!here.has(slot)) result.delete(slot)
  for (const [slot, id] of here) if (before.get(slot) !== id) result.set(slot, id)
  return { ...grantStyles(remote, local.unlocked), equipped: [...result.values()] }
}
