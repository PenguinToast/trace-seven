import { cards } from '../catalog.ts'
import { cardHints, icePreview } from '../registry.ts'
import type { Face } from '../types.ts'
import type { Context } from './context.ts'
import { counters, iceBlank, spec, strength } from './shared.ts'

// An inactive face misses the run-start trigger. On a flip keep
// external strength adjustments, but replace printed types and rows.
export function runStartIce(ice: Face, via: string) {
  const next = cardHints[ice.id!]?.eventIceFace
  if (!next || !ice.rezzed || iceBlank(ice) || !cards[via]?.subtypes.includes('run')) return ice
  return { ...ice, id: next, iceTypes: undefined, subs: undefined,
    strength: strength(ice) + (cards[next].strength ?? 0) - (spec(ice).strength ?? 0) }
}

export function stopsOnRez(x: Context, ice: Face) {
  const required = cardHints[ice.id!]?.stopOnRezUnless
  return !!required && !ice.rezzed && !iceBlank(ice) &&
    !x.breakers.some(f => spec(f).subtypes.includes(required))
}

export function breaksLocked(x: Context, ice: Face, install?: Face) {
  const required = cardHints[ice.id!]?.breakRequires
  return !!required && !iceBlank(ice) && !(install && spec(install).subtypes.includes(required)) &&
    !x.breakers.some(f => spec(f).subtypes.includes(required))
}

export const advancedDamage = (ice: Face) =>
  counters(ice) && !iceBlank(ice) ? cardHints[ice.id!]?.advancedEncounterDamage ?? 0 : 0

export function passTag(ice: Face, bank: number) {
  const fee = cardHints[ice.id!]?.passPowerTagCost
  return fee !== undefined && bank >= fee && (!ice.rezzed || !!counters(ice, 'power')) && !iceBlank(ice)
}

// These are alternatives to breaking the printed subroutines. An
// extra or replaced row can introduce a stop the toll cannot answer.
export function printedToll(x: Context, ice: Face, clicks: number) {
  const hint = cardHints[ice.id!]
  if (!hint || !(hint.tollPerSub || hint.loseClickOrEnd || hint.endOrTag || hint.endOrTagCost) ||
      ice.subs?.some(t => t.granted || t.subEffect?.replacement)) return
  const live = ice.subs?.filter(t => !t.broken && !t.fired).map(t => t.subEffect) ??
    icePreview[ice.id!].subs
  const tags = live.filter(t => t?.tag).length
  const stop = live.some(t => t?.end)
  let spent = 0, cost = live.length * (hint.tollPerSub ?? 0)
  if (hint.loseClickOrEnd && stop) {
    if (!clicks) return
    spent = 1
  }
  if (hint.endOrTag && clicks && live.some(t => !t?.tag)) spent = 1
  if (hint.endOrTagCost && stop) cost += (x.v.runner.tags ?? 0) + tags
  return { cost, clicks: spent, tags, damage: 0, risk: spent * 1.2 + tags * 1.8 }
}
