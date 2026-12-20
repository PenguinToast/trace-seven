import type { Face, Server } from '../../types.ts'
import { spec } from '../shared.ts'
import { cardHints } from '../../registry.ts'
import type { Context } from '../context.ts'
import { breakCost, firstEncounter, iceTypes, price, supports } from '../encounters.ts'
import { icePool } from './ice.ts'

function candidates(x: Context, layer: Face) {
  const known = layer.id ?? layer.seenId
  return known ? [[known, 1] as const] : x.opponent?.list ? icePool(x) : []
}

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
    let mass = 0, value = 0
    for (const [id, copies] of candidates(x, layer)) {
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

function bindSubtypes(x: Context, site: Server) {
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

// Score one legal assignment on the whole server before any unrezzed
// ice is sampled. A newly affordable break gets priority over a small
// pump saving. The actual choice menu uses the same public estimate.
export function strengthValue(x: Context, b: Face, site: Server, amount: number, via: string) {
  const boosted = { ...x, runBoost: { breaker: b, amount } }
  let gain = 0
  for (const layer of site.ice) {
    let mass = 0, value = 0
    for (const [id, copies] of candidates(x, layer)) {
      mass += copies
      const face = layer.id ? layer : { ...layer, id }
      const ice = layer === site.ice.at(-1) ? firstEncounter(x, face) : face
      if (!supports(b.id!, ice)) continue
      const before = price(x, ice, site, via), after = price(boosted, ice, site, via)
      if (before !== after) value += copies * Math.max(-12, Math.min(12, before - after))
    }
    if (mass) gain += value / mass
  }
  return gain
}

export function bindRun(x: Context, site: Server, via: string) {
  x = bindSubtypes(x, site)
  if (x.runBoost !== undefined || x.v.run || !site.ice.length || !x.breakers.length) return x
  const source = x.v.rig.find(f => !f.suppressed && !f.facedown && cardHints[f.id!]?.chooseBreakerStrength)
  if (!source) return x
  const amount = cardHints[source.id!]!.chooseBreakerStrength!
  const targets = x.breakers.filter(f => x.v.rig.includes(f) && spec(f).subtypes.includes('icebreaker'))
  let high = -Infinity, breaker: Face | undefined
  for (const b of targets) {
    const value = targets.length === 1 ? 0 : strengthValue(x, b, site, amount, via)
    if (value > high) { high = value; breaker = b }
  }
  return breaker ? { ...x, runBoost: { breaker, amount } } : x
}
