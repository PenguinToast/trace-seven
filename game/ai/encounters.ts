import { cards } from '../catalog.ts'
import type { Action, Face, Server, View } from '../types.ts'
import type { Context } from './context.ts'
import { counters, has, remote, spec, strength, subtypes, threat } from './shared.ts'

// The UI hints and bot have the same information. Estimate prices from the
// public printing and use the rules engine's exact quotes in an encounter.
const types: Record<string, string> = { fracter: 'barrier', killer: 'sentry', decoder: 'code gate', ai: 'ai' }
type Rates = { cost: number; batch: number; boost: number; fee: number }
const rates: Record<string, Rates> = Object.create(null)
export const classes: Record<string, string> = Object.create(null)
for (const q of Object.values(cards)) {
  if (!q.subtypes.includes('icebreaker')) continue
  classes[q.id] = types[q.subtypes.find((t) => types[t]) || ''] || 'ai'
  const br = q.text.match(/(\d+)\[credit\]: Break (?:up to )?(\d+|any number)/)
  const pump = q.text.match(/(\d+)\[credit\]: \+(\d+) strength/)
  rates[q.id] = {
    cost: br ? Number(br[1]) : 1,
    batch: br ? Number(br[2]) || 99 : 1,
    boost: pump ? Number(pump[2]) : 0,
    fee: pump ? Number(pump[1]) : 0,
  }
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

function breaksNeeded(ice: Face) {
  const left = remaining(ice)?.length
  if (ice.id === 'envelopment') {
    if (!ice.rezzed) return 4
    // Break the end-the-run subroutines and let Envelopment trash itself.
    return Math.max(0, counters(ice, 'power') - (ice.subs?.length || 0) + (left || 0))
  }
  return left ?? spec(ice)?.text.match(/\[subroutine\]/gi)?.length ?? 1
}

export function breakCost(x: Context, b: Face, ice: Face, s?: Server, via = '') {
  const { v } = x, id = b.id || ''
  if (!ice.id || !rates[id] || !supports(id, ice)) return Infinity
  const n = breaksNeeded(ice)
  if (!n) return 0
  const fresh = b.strength === undefined
  const base = fresh ? installBonus(x, id) : 0
  const diff = Math.max(0, iceStrength(v, ice, s) - strength(b) - base)
  const emblems = counters(b, 'power')
  const virus = counters(b, 'virus')
  const barrier = (ice.iceTypes ?? spec(ice).subtypes).includes('barrier')
  let { cost, batch, boost, fee } = rates[id]
  switch (id) {
    case 'unity':
      boost = Math.max(1, x.breakers.length)
      fee = 1
      break
    case 'marjanah':
      cost = x.m.success ? 1 : 2
      break
    case 'revolver':
      return (fresh ? 7 : emblems + 1) >= n ? Math.ceil(diff / 3) * 2 : Infinity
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
      if (cards[via]?.subtypes.includes('run')) fee = 1
      break
    case 'lobisomem':
      if (barrier && !emblems && !fresh) return Infinity
      break
    case 'tunnel_vision':
      if (!s?.marked) return Infinity
      break
    case 'euler':
      cost = fresh ? 0 : 2
      batch = 2
      break
    case 'odore':
      if (subtypes(v, 'virtual') >= 3) cost = 0
      break
    case 'matryoshka':
      if (!b.hosted?.length) return Infinity
      break
    case 'penrose':
      if (barrier && !fresh) return Infinity
      break
    case 'corsair':
      boost = 3
      fee = 1
      break
    case 'living_mural':
      if (!fresh && !s?.ice.some((t) => t.hosted?.includes(b))) return Infinity
      break
    case 'slap_vandal':
      if (n > 1 || (!fresh && !ice.hosted?.includes(b))) return Infinity
      break
    case 'umbrella':
      if (!ice.hosted?.some((t) => spec(t)?.subtypes.includes('trojan'))) return Infinity
  }
  if (diff && !boost) return Infinity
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
  const n = remaining(ice)?.length ?? 2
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
  for (const b of x.breakers) cheapest = Math.min(cheapest, breakCost(x, b, ice, s, via))
  return cheapest
}

export const quote = (a: Action) => Number(a.label.match(/(\d+) cr(?:edits?)?\b/i)?.[1] || 0)

export function subDanger(text: string): number {
  if (/end the run|cannot steal/i.test(text)) return 14
  if (/core damage|trash.*installed|trash.*program/i.test(text)) return 12
  if (/damage|tag\b/i.test(text)) return 9
  if (/trash this ice/i.test(text)) return -2
  if (/credit/.test(text)) return 4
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
  const labels = remaining(ice)?.map((t) => t.label) || []
  const text = labels.join(' ')
  const dangerous = labels.filter((s) => subDanger(s) >= 9).length
  if (spec(ice)?.subtypes.includes('bioroid') && /Lose \[click\]/.test(spec(ice).text)) {
    const n = spec(ice).text.includes('Lose [click][click]') ? 2 * Math.ceil(dangerous / 2) : dangerous
    if (clicks >= n) return { cost: 0, clicks: n, risk: n * 1.2, damage: 0 }
  }
  if (
    !labels.length ||
    /end the run|cannot steal|trash.*(?:installed|program)|core damage/.test(text.toLowerCase())
  )
    return
  const damage = Array.from(text.matchAll(/(\d+) (?:net|meat) damage/gi)).reduce((n, q) => n + Number(q[1]), 0)
  return {
    cost: 0,
    clicks: 0,
    risk: 0.5 * labels.length + 1.1 * damage + (text.includes('tag') && !x.style.tags ? 1.8 : 0),
    damage,
  }
}
