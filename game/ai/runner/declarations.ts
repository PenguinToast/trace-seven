import type { Face, Server } from '../../types.ts'
import { cardHints } from '../../registry.ts'
import type { Context } from '../context.ts'
import { breakCost, firstEncounter, iceTypes, price } from '../encounters.ts'
import { icePool } from './ice.ts'

// Select once, using only revealed types and the registered mix.
// The projected breaker cannot choose a new subtype at each layer
// or peek at a sample before declaring. The live menu uses this
// same score if the source and the planned server still exist.
export function subtypeValue(x: Context, b: Face, site: Server, type: string) {
  // The installed copy may already display a default during its prompt.
  if (x.v.choices?.some(t => t.source === b.uid))
    x = { ...x, v: { ...x.v, choices: x.v.choices.filter(t => t.source !== b.uid) } }
  const others = { ...x, breakers: x.breakers.filter(f => f.uid !== b.uid) }
  let total = 0
  for (const layer of site.ice) {
    const known = layer.id ?? layer.seenId
    let mass = 0, value = 0
    for (const [id, copies] of known ? [[known, 1] as const] : icePool(x)) {
      mass += copies
      const face = { ...layer, id }
      const ice = layer === site.ice.at(-1) ? firstEncounter(x, face) : face
      if (!iceTypes(ice).includes(type)) continue
      const cost = breakCost(x, b, ice, site)
      value += copies * Math.max(0, Math.min(12, price(others, ice, site)) - cost)
    }
    if (mass) total += value / mass
  }
  return total
}

export function bindSubtypes(x: Context, site: Server) {
  for (const b of x.breakers) {
    const types = cardHints[b.id!]?.declaredIceTypes
    if (!types || x.v.choices?.some(t => t.source === b.uid)) continue
    let high = -Infinity, value: string | undefined
    for (const type of types) {
      const gain = subtypeValue(x, b, site, type)
      if (gain > high) { value = type; high = gain }
    }
    const choice = { source: b.uid, id: b.id!, effect: '', value }
    x = { ...x, v: { ...x.v, choices: [...x.v.choices ?? [], choice] } }
  }
  return x
}
