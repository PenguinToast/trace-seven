import { cards } from '../catalog.ts'
import { cardHints, icePreview } from '../registry.ts'
import type { Face, Server, SubEffect } from '../types.ts'
import type { Context } from './context.ts'
import { counters, iceBlank, remote, spec, strength } from './shared.ts'
import { corpTraits } from './traits.ts'

// Same scale as subDanger. A new board also invalidates plans for
// later visits when the current access itself is unaffected.
export const installThreat = { later: 1, possible: 9, visible: 11 } as const

// An ordinary ice install is behind us. An inward install, a new
// upgrade, or moving the very agenda we came for can change this
// breach. Prefer breaking a visible answer over a blind installation.
export function installDanger(x: Context, s: Server, fx: SubEffect, guards?: Set<string>): number {
  const { installFrom, iceOnly } = fx
  if (!installFrom) return 0
  const { corp } = x.v
  let danger = 0
  function candidate(id: string, from: string, known: boolean) {
    const c = cards[id]
    if (iceOnly && (c.type !== 'ice' || iceOnly === 'inwardBioroid' && !c.subtypes.includes('bioroid'))) return
    if (c.type === 'operation') return
    if (known && c.type === 'upgrade') guards?.add(id)
    const inward = c.type === 'ice' && iceOnly && iceOnly !== 'outer'
    const defense = inward || corpTraits.protectsAccess.has(id) || corpTraits.priorityUpgrades.has(id)
    const affordable = iceOnly === 'inwardBioroid' || (c.cost ?? 0) <= corp.credits
    const movesPrize = from === s.id && c.type === 'agenda' || remote(s) && (c.type === 'asset' || c.type === 'agenda')
    const risk = defense && affordable && known ? installThreat.visible :
      inward || c.type === 'upgrade' || movesPrize ? installThreat.possible : installThreat.later
    danger = Math.max(danger, risk)
  }
  function pile(from: string, size: number, known: readonly (string | null | undefined)[]) {
    let hidden = size
    for (const id of known.slice(0, size)) if (id) {
      candidate(id, from, true)
      hidden--
    }
    if (!hidden || danger >= installThreat.possible) return
    const opp = x.v.side === 'runner' && x.opponent
    if (!opp || !opp.list) danger = Math.max(danger, iceOnly === 'outer' ? installThreat.later : installThreat.possible)
    else for (const id in opp.list) {
      if (opp.possible(id)) candidate(id, from, false)
      if (danger >= installThreat.possible) break
    }
  }
  if (installFrom === 'rd5') pile('rd', Math.min(5, corp.deck), x.rd ?? [])
  if (installFrom === 'archives' || installFrom === 'hqArchives')
    pile('archives', corp.discard.length, corp.discard.map(f => f.id))
  if (installFrom === 'hq' || installFrom === 'hqArchives')
    pile('hq', corp.hand.length, x.v.side === 'corp' ? corp.hand.map(f => f.id) : x.opponent?.held ?? [])
  return danger
}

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
