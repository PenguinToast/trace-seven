import { cards } from '../catalog.ts'
import { breakerRates, icePreview } from '../registry.ts'
import type { Face, Server, SubEffect, View } from '../types.ts'
import type { Context } from './context.ts'
import { counters, has, remote, spec, strength, subtypes, threat } from './shared.ts'

// The UI hints and bot have the same information. Estimate prices from the
// public rates and use the rules engine's exact quotes in an encounter.
const types: Record<string, string> = { fracter: 'barrier', killer: 'sentry', decoder: 'code gate', ai: 'ai' }
export const classes: Record<string, string> = Object.create(null)
for (const q of Object.values(cards)) {
  if (!q.subtypes.includes('icebreaker')) continue
  classes[q.id] = types[q.subtypes.find((t) => types[t]) || ''] || 'ai'
}
export function supports(id: string, ice: Face) {
  const sub = ice.iceTypes ?? spec(ice)?.subtypes ?? []
  return (
    classes[id] === 'ai' ||
    sub.includes(classes[id]) ||
    (['lobisomem', 'penrose'].includes(id) && sub.includes('barrier'))
  )
}
export function activeBreakers(v: View) {
  const tools = v.rig.filter((f) => classes[f.id || ''])
  for (const s of v.servers)
    for (const ice of s.ice) for (const f of ice.hosted || []) if (classes[f.id || '']) tools.push(f)
  return tools
}

export const remaining = (ice: Face) => ice.subs?.filter((t) => !t.broken && !t.fired)

function iceStrength(v: View, ice: Face, s?: Server) {
  if (!ice.rezzed && ice.id === 'palisade' && s && remote(s)) return 4
  if (!ice.rezzed && ice.id === 'pharos' && counters(ice) >= 3) return 10
  if (ice.id === 'sandstone' && !v.run) return strength(ice) - 1
  return strength(ice)
}

// Hypothetical installs have printed strength. Installed breakers carry
// their current strength on the public face, including these modifiers.
function installBonus(x: Context, id: string) {
  switch (id) {
    case 'gauss': return 3
    case 'shibboleth': return threat(x.v) >= 4 ? -2 : 0
    case 'begemot': return 1
    case 'rising_tide': return x.v.runner.discard.filter((t) => classes[t.id || ''] === 'barrier').length
    case 'echelon': return x.breakers.length
    default: return 0
  }
}

// Use live subroutines whenever possible. They include effects added by
// other cards and can differ even for two copies of the same ice.
export function iceEffects(ice: Face, s?: Server) {
  if (ice.rezzed && ice.subs) {
    const effects: (SubEffect | undefined)[] = []
    for (const sub of ice.subs)
      if (!sub.broken && !sub.fired) effects.push(sub.subEffect)
    return effects
  }
  const preview = icePreview[ice.id ?? '']?.subs ?? []
  if (ice.id === 'winchester' && s?.id !== 'hq') return preview.slice(0, 2)
  return preview
}

export function canEndRun(id: string) {
  return icePreview[id]?.subs.some(fx => fx.end) ?? false
}

function breaksNeeded(ice: Face, s?: Server) {
  const list = iceEffects(ice, s)
  return ice.id === 'envelopment' ? list.filter(fx => !fx?.selfTrash).length : list.length
}

export function breakCost(x: Context, b: Face, ice: Face, s?: Server, via = '') {
  return activationCost(x, b, ice, breaksNeeded(ice, s), s, via)
}

function activationCost(x: Context, b: Face, ice: Face, n: number, s?: Server, via = '') {
  const { v } = x, id = b.id || ''
  if (!ice.id || !classes[id] || !supports(id, ice)) return Infinity
  if (!n) return 0
  const fresh = b.strength === undefined
  const base = fresh ? installBonus(x, id) : 0
  const diff = Math.max(0, iceStrength(v, ice, s) - strength(b) - base)
  const emblems = counters(b, 'power')
  const virus = counters(b, 'virus')
  const barrier = (ice.iceTypes ?? spec(ice).subtypes).includes('barrier')
  // Non-credit or variable abilities need seat-visible estimates below.
  // An unknown rate must never turn into a free break.
  let { cost = Infinity, batch = 0, boost = 0, fee = Infinity } = breakerRates[id] ?? {}
  switch (id) {
    case 'boi_tata':
      cost = 2
      fee = 3
      break
    case 'unity':
      boost = Math.max(1, x.breakers.length)
      break
    case 'marjanah':
      cost = x.m.success ? 1 : 2
      break
    case 'revolver':
      if ((fresh ? 7 : emblems + 1) < n) return Infinity
      batch = 1
      break
    case 'audrey_v2':
      return virus * 2 >= n && Math.ceil(diff / 3) <= v.runner.hand.length ? 0 : Infinity
    case 'hantu':
      return diff <= 2 * (fresh ? 2 : virus) ? n : Infinity
    case 'propeller':
      return diff <= 2 * (fresh ? 4 : emblems) ? n : Infinity
    case 'banner':
      return diff ? Infinity : 2
    case 'curupira':
      if (emblems >= 3) return 0
      break
    case 'pressure_spike':
      if (threat(v) >= 4) boost = 9
      break
    case 'tremolo':
      cost = Math.max(0, 3 - subtypes(v, 'cybernetic'))
      break
    case 'hyperbaric':
      boost = 1
      fee = 2
      break
    case 'sang_kancil':
      fee = cards[via]?.subtypes.includes('run') ? 1 : 3
      break
    case 'lobisomem':
      if (barrier && !emblems && !fresh) return Infinity
      break
    case 'tunnel_vision':
      if (!s?.marked) return Infinity
      batch = 2
      break
    case 'euler':
      if (fresh) cost = 0
      break
    case 'odore':
      if (subtypes(v, 'virtual') >= 3) cost = 0
      break
    case 'matryoshka':
      if (!b.hosted?.length) return Infinity
      batch = cost = 1
      break
    case 'utae':
      batch = cost = 1
      break
    case 'penrose':
      if (barrier && !fresh) return Infinity
      boost = 3
      fee = 1
      break
    case 'afterimage':
      boost = 2
      fee = 1
      break
    case 'corsair':
      boost = 3
      fee = 1
      break
    case 'living_mural':
      batch = 1
      if (!fresh && !s?.ice.some((t) => t.hosted?.includes(b))) return Infinity
      break
    case 'slap_vandal':
      batch = cost = 1
      if (n > 1 || (!fresh && !ice.hosted?.includes(b))) return Infinity
      break
    case 'umbrella':
      batch = 3
      if (!ice.hosted?.some((t) => spec(t)?.subtypes.includes('trojan'))) return Infinity
  }
  if (!batch || (diff && !boost)) return Infinity
  const pump = diff ? fee * Math.ceil(diff / boost) : 0
  if (pump && ['penrose', 'afterimage', 'corsair'].includes(id)) {
    const stealth = v.rig.reduce(
      (n, p) => n + (spec(p)?.subtypes.includes('stealth') ? counters(p, 'credit') : 0),
      0,
    )
    if (stealth < pump) return Infinity
  }
  return pump + Math.ceil(n / batch) * cost
}
export function price(x: Context, ice: Face, s?: Server, via = '') {
  if (!ice.id) return Infinity
  const n = breaksNeeded(ice, s)
  const free = (ice.hosted ?? []).reduce((q, f) => q + (f.id === 'botulus' ? counters(f, 'virus') : 0), 0)
  const endurance = counters(
    x.v.rig.find((t) => t.id === 'endurance'),
    'power',
  )
  if (
    free + 2 * Math.floor(endurance / 2) >= n ||
    (free + 2 >= n && x.v.rig.some((f) => x.m.marks?.[f.uid] === ice.uid))
  )
    return 0
  let cheapest = Infinity
  for (const b of x.breakers) cheapest = Math.min(cheapest, activationCost(x, b, ice, n, s, via))
  return cheapest
}

export function subDanger(fx?: SubEffect): number {
  if (fx?.end || fx?.noSteal) return 14
  if (fx?.core || fx?.trash) return 12
  if (fx?.damage || fx?.damagePerTag || fx?.tag) return 9
  if (fx?.selfTrash) return -2
  if (fx?.credit) return 4
  return 1
}
export function openIce(x: Context, ice: Face, s: Server, clicks: number, budget: number) {
  const { v } = x
  if (ice.hosted?.some((f) => f.id === 'chisel') && (strength(ice) <= 0 || has(v.rig, 'devil_charm')))
    return { cost: 0, clicks: 0, risk: 0.25, damage: 0 }
  if (
    has(v.rig, 'arruaceiras_crew') &&
    budget >= 2 &&
    strength(ice) <=
      2 +
        counters(
          v.rig.find((f) => f.id === 'leech'),
          'virus',
        ) +
        (has(v.rig, 'devil_charm') ? 6 : 0)
  )
    return { cost: 2, clicks: 0, risk: 0.3, damage: 0 }
  if (
    has(v.rig, 'self_modifying_code') &&
    (!v.decklist || Object.keys(v.decklist).some((id) => supports(id, ice))) &&
    budget >= 7
  )
    return { cost: 7, clicks: 0, risk: 1, damage: 0 }
  if (!ice.id) return
  const effects = iceEffects(ice, s)
  const clickCost = icePreview[ice.id]?.clicks
  if (clickCost) {
    const dangerous = effects.filter(fx => subDanger(fx) >= 9).length
    const n = clickCost * Math.ceil(dangerous / clickCost)
    if (clicks >= n) return { cost: 0, clicks: n, risk: n * 1.2, damage: 0 }
  }
  if (effects.some(fx => subDanger(fx) >= 12)) return
  const damage = effects.reduce((n, fx) => n + (fx?.damagePerTag ? v.runner.tags ?? 0 : fx?.damage ?? 0), 0)
  const tag = effects.some(fx => fx?.tag)
  return {
    cost: 0,
    clicks: 0,
    risk: 0.5 * effects.length + 1.1 * damage + (tag && !x.runnerStyle().tags ? 1.8 : 0),
    damage,
  }
}
