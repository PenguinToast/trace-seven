import { cards } from '../catalog.ts'
import type { Action, Face, Server, View } from '../types.ts'
import type { Context } from './context.ts'
import { bank, counters, has, plan, type Plan, remote, spec, strength, subtypes, threat } from './shared.ts'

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

const remaining = (ice: Face) => ice.subs?.filter((t) => !t.broken && !t.fired)
export function breakCost(x: Context, b: Face, ice: Face, s?: Server, via = '') {
  const { v } = x,
    id = b.id || ''
  if (!ice.id || !rates[id] || !supports(id, ice)) return Infinity
  let power = strength(ice)
  if (!ice.rezzed && ice.id === 'palisade' && s && remote(s)) power = 4
  if (ice.id === 'sandstone' && !v.run) power--
  if (!ice.rezzed && ice.id === 'pharos' && counters(ice) >= 3) power = 10
  const fresh = b.strength === undefined
  const base = fresh
    ? id === 'gauss'
      ? 3
      : id === 'shibboleth' && threat(v) >= 4
        ? -2
        : id === 'begemot'
          ? 1
          : id === 'rising_tide'
            ? v.runner.discard.filter((t) => classes[t.id || ''] === 'barrier').length
            : id === 'echelon'
              ? x.breakers.length
              : 0
    : 0
  const diff = Math.max(0, power - strength(b) - base)
  const left = remaining(ice)
  const n =
    ice.id === 'envelopment'
      ? ice.rezzed
        ? Math.max(0, counters(ice, 'power') - (ice.subs?.length || 0) + (left?.length || 0))
        : 4
      : (left?.length ?? spec(ice)?.text.match(/\[subroutine\]/gi)?.length ?? 1)
  if (!n) return 0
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
  return Math.min(...x.breakers.map((b) => breakCost(x, b, ice, s, via)))
}

export function runFunding(v: View, s: Server, id: string) {
  let total = id === 'overclock' ? 5 : id === 'trick_shot' || id === 'aircheck' ? 4 : 0
  if (id === 'debbie_downtown_moreira') total += bank(v, id)
  total += v.corp.badPub ?? 0
  for (const t of v.rig)
    if (
      t.id === 'penumbral_toolkit' ||
      t.id === 'trickster_taka' ||
      t.id === 'mantle' ||
      (t.id === 'cezve' && !remote(s))
    )
      total += counters(t, 'credit')
  return total
}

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
  const labels = remaining(ice)?.map((t) => t.label) || []
  const text = labels.join(' ')
  const dangerous = labels.filter((s) => subDanger(s) >= 9).length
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
function optionsBudget(v: View) {
  const s = v.servers.find((s) => s.id === v.run?.server)
  return (
    v.runner.credits +
    (v.run?.credits || 0) +
    (s ? runFunding(v, s, '') - (v.corp.badPub || 0) : 0) +
    v.runner.other.reduce((n, t) => n + counters(t, 'credit'), 0)
  )
}
export const quote = (a: Action) => Number(a.label.match(/(\d+) cr(?:edits?)?\b/i)?.[1] || 0)
export function encounterValue(x: Context, a: Action, b: Face, ice: Face): Plan | undefined {
  const { v } = x
  if (!remaining(ice)?.length || v.phase !== 'encounter-ice') return
  const id = b.id || '',
    s = x.server(v.run?.server),
    l = a.label.toLowerCase()
  const protection = 'Stop the dangerous subroutines using the available counters or credits.'
  const lower = 'Lower the ice’s strength to remove it or activate a breaker.'
  if (id === 'arruaceiras_crew' && /trash the ice/.test(l)) return plan(24, lower)
  if (
    id === 'arruaceiras_crew' &&
    (strength(ice) <=
      2 +
        counters(
          v.rig.find((t) => t.id === 'leech'),
          'virus',
        ) ||
      x.style.tags)
  )
    return plan(19, lower)
  if (id === 'leech' && has(v.rig, 'arruaceiras_crew') && strength(ice) > 0) return plan(20, lower)
  if (id === 'banner') return plan(8, protection)
  if (id === 'self_modifying_code' && !Number.isFinite(price(x, ice, s)))
    return plan(5, 'Fetch the missing breaker during the encounter.')
  if (/\bbreak\b/.test(l) && !a.dynamic) {
    if (a.kind === 'runner-ability') return plan(5, protection)
    const count = Number(l.match(/break (?:up to )?(\d+)/)?.[1] || 1)
    const costly = /trash revolver/.test(l)
    const free = /0 cr\b|spend a virus/.test(l)
    return plan((free ? 17 : costly ? 1 : 8) + Math.min(count, 5) * 0.21 - 0.08 * quote(a), protection)
  }
  if (
    classes[id] &&
    supports(id, ice) &&
    strength(b) < strength(ice) &&
    (/strength|power counter/.test(l) || a.dynamic === 'pump')
  ) {
    const all = breakCost(x, b, ice, s)
    const one = remaining(ice)!.slice(0, 1)
    const limited = Number.isFinite(all) ? all : breakCost(x, b, { ...ice, subs: one }, s)
    if (limited <= optionsBudget(v))
      return plan(
        id === 'pressure_spike' && l.includes('+9') ? 16 : 6 - 0.08 * limited,
        'Reach the strength required to use this breaker.',
      )
  }
}
