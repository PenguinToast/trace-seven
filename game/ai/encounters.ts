import { cards } from '../catalog.ts'
import { allocate, breakPool, type BreakPool, type Layer, type Quote, type Spend } from './breakDiscounts.ts'
import { breakerRates, cardHints, icePreview } from '../registry.ts'
import type { Face, Server, SubEffect, View } from '../types.ts'
import type { Context } from './context.ts'
import { programFits, programPrice } from './runner/programs.ts'
import { coreCost, sufferedCore } from './runner/core.ts'
import { counters, has, remote, spec, strength, subtypes, threat, visitRig } from './shared.ts'

// Both hints and bots estimate prices from public rates and use the
// rules engine's exact quotes in an encounter.
const types: Record<string, string> = { fracter: 'barrier', killer: 'sentry', decoder: 'code gate', ai: 'ai' }
export const classes: Record<string, string> = Object.create(null)
for (const q of Object.values(cards)) {
  if (!q.subtypes.includes('icebreaker')) continue
  classes[q.id] = types[q.subtypes.find((t) => types[t]) || ''] || 'ai'
}
const coreIce = ['barrier', 'sentry', 'code gate']
function iceTypes(ice: Face) {
  // Live encounters carry current types. Between runs a hosted
  // Chromatophores still opens this route to all three breaker classes.
  return ice.iceTypes ?? (ice.hosted?.some(f => f.id === 'chromatophores') ? coreIce : spec(ice)?.subtypes ?? [])
}
export function hostedBypassCost(ice: Face, s: Server) {
  if (!ice.hosted?.some(t => t.id === 'physarum_entangler' && !t.suppressed) ||
      iceTypes(ice).includes('barrier') || (!ice.rezzed && cardHints[ice.id!]?.purgeOnRez)) return Infinity
  return ice.subs?.length ?? iceEffects(ice, s).length
}
// The exact quote is available only when the ice can actually rez.
export function iceFee(x: Context, f: Face, s?: Server) {
  const modifier = (id?: string) => {
    const rule = id && cardHints[id]?.iceRezModifier
    return rule && (!rule.subtype || iceTypes(f).includes(rule.subtype)) ? rule.amount : 0
  }
  let cost = (spec(f).cost ?? 0) + modifier(x.v.runSource?.id)
  for (const t of x.v.rig) if (!t.suppressed) cost += modifier(t.id)
  if (s) for (const t of s.root) if (t.rezzed && !t.suppressed) cost += modifier(t.id)
  return Math.max(0, cost)
}

export function supports(id: string, ice: Face) {
  if (cardHints[ice.id!]?.fracterOnly && classes[id] !== 'barrier') return false
  const sub = iceTypes(ice)
  return (
    classes[id] === 'ai' ||
    sub.includes(classes[id]) ||
    (['lobisomem', 'penrose'].includes(id) && sub.includes('barrier'))
  )
}
export function activeBreakers(v: View) {
  const tools: Face[] = []
  visitRig(v, f => {
    if (!f.suppressed && classes[f.id!]) tools.push(f)
  })
  return tools
}

export const remaining = (ice: Face) => ice.subs?.filter((t) => !t.broken && !t.fired)

export function iceStrength(v: View, ice: Face, s?: Server) {
  if (!ice.rezzed && ice.id === 'palisade' && s && remote(s)) return 4
  if (!ice.rezzed && ice.id === 'pharos' && counters(ice) >= 3) return 10
  if (ice.id === 'sandstone' && !v.run) return strength(ice) - 1
  return strength(ice)
}

// Hypothetical installs have printed strength. Installed breakers carry
// their current strength on the public face, including these modifiers.
function installBonus(x: Context, id: string) {
  if (cardHints[id]?.coreStrength) return coreCost(id) + (x.opponent?.list ? sufferedCore(x.v.runner) : 0)
  switch (id) {
    case 'gauss': return 3
    case 'living_mural': return threat(x.v) >= 4 ? 3 : 0
    case 'shibboleth': return threat(x.v) >= 4 ? -2 : 0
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

// N-Pot always offers three printed subroutines, but the second and
// third cannot end the run below their threat thresholds.
export function livePotSubs(v: View, ice: Face) {
  const count = 1 + Number(threat(v) >= 2) + Number(threat(v) >= 4)
  return ice.subs ? ice.subs.filter((sub, i) => (i < count || i >= 3) && !sub.broken && !sub.fired).length : count
}

function breaksNeeded(ice: Face, s?: Server) {
  const list = iceEffects(ice, s)
  return ice.id === 'envelopment' ? list.filter(fx => !fx?.selfTrash).length : list.length
}

export function breakCost(x: Context, b: Face, ice: Face, s?: Server, via = '') {
  return activationCost(x, b, ice, breaksNeeded(ice, s), s, via)
}

function activationCost(x: Context, b: Face, ice: Face, n: number, s?: Server, via = '', reduction = 0) {
  const { v } = x, id = b.id || ''
  if (!ice.id || !classes[id] || !supports(id, ice)) return Infinity
  if (!n) return 0
  const fresh = b.strength === undefined
  const base = fresh ? installBonus(x, id) : 0
  const diff = Math.max(0, iceStrength(v, ice, s) - reduction - strength(b) - base)
  const emblems = counters(b, 'power')
  const virus = counters(b, 'virus')
  const barrier = iceTypes(ice).includes('barrier')
  // Non-credit or variable abilities need seat-visible estimates below.
  // An unknown rate must never turn into a free break.
  let { cost = Infinity, batch = 0, boost = 0, fee = Infinity } = breakerRates[id] ?? {}
  const rule = cardHints[id]?.discount
  if (rule?.gripPump && rule.counter)
    return counters(b, rule.counter) * rule.amount >= n && Math.ceil(diff / rule.gripPump) <= v.runner.hand.length ? 0 : Infinity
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
      if (fresh || b.installedThisTurn) cost = 0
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
function paidCost(x: Context, ice: Face, n: number, s?: Server, via = '', reduction = 0, allocating = false) {
  if (!ice.id) return Infinity
  if (!n) return 0
  let cheapest = ice.id === 'n_pot' ? 3 * n : Infinity
  for (const b of x.breakers) {
    // The allocator already accounts for the breaker's counters and grip.
    if (allocating && cardHints[b.id!]?.discount?.gripPump) continue
    cheapest = Math.min(cheapest, activationCost(x, b, ice, n, s, via, reduction))
  }
  return cheapest
}

const needed = (x: Context, ice: Face, s?: Server) =>
  ice.id === 'n_pot' ? livePotSubs(x.v, ice) : breaksNeeded(ice, s)

// Standalone quotes don't assume strength changes. A complete route
// uses planBreak so it cannot reuse these resources on the next layer.
export function price(x: Context, ice: Face, s?: Server, via = '') {
  if (!ice.id) return Infinity
  const n = needed(x, ice, s)
  if (!cardHints[ice.id!]?.fracterOnly) {
    let free = 0
    for (const { rule, uses, target } of breakPool(x).tools) {
      if (rule.kind === 'break' && !rule.gripPump && !rule.afterBreak && (!target || target === ice.uid))
        free += rule.amount * uses
    }
    if (free >= n) return 0
  }
  return paidCost(x, ice, n, s, via)
}

export function planBreak(
  x: Context, ice: Face, s: Server, via = '', pool = breakPool(x),
  { rezBudget = Infinity, credits = Infinity }: { rezBudget?: number; credits?: number } = {},
): Quote {
  if (!pool.tools.length) return { cost: paidCost(x, ice, needed(x, ice, s), s, via), grip: 0, used: {} }
  if (!x.hard) return { cost: price(x, ice, s, via), grip: 0, used: {} }
  if (!ice.id) return { cost: Infinity, grip: 0, used: {} }
  const layers: Layer[] = []
  function add(f: Face) {
    layers.push({
      ice: f, strength: iceStrength(x.v, f, s), subs: needed(x, f, s),
      canWeakenOnEncounter: f.uid !== x.v.run?.ice || x.v.phase !== 'encounter-ice' ||
        !!cardHints[x.v.focus?.id ?? '']?.discount?.onEncounter,
      price: (n, reduction) => paidCost(x, f, n, s, via, reduction, true),
    })
  }
  add(ice)
  for (let i = s.ice.indexOf(ice) - 1; i >= 0; i--) {
    const layer = s.ice[i]
    if (!layer.rezzed) {
      // Even with an open deck list, the Runner cannot identify a
      // particular facedown copy. Only the Corp can quote its rez cost.
      if (x.v.side !== 'corp') continue
      const fee = x.opponent?.list ? iceFee(x, layer, s) : spec(layer)?.cost ?? 0
      if (fee > rezBudget) continue
      rezBudget -= fee
    }
    add(layer)
  }
  return allocate(pool, layers, credits)
}

export function subDanger(fx?: SubEffect): number {
  if (fx?.end || fx?.noSteal) return 14
  if (fx?.core || fx?.trash) return 12
  if (fx?.damage || fx?.damagePerTag || fx?.tag) return 9
  if (fx?.selfTrash) return -2
  if (fx?.credit) return 4
  return 1
}

// Estimate a new program's install and break together. During the actual
// search the menu supplies exact legal candidates and install prices.
export function encounterInstallCost(x: Context, id: string, ice: Face, s?: Server, installCost?: number): number {
  const setup = installCost ?? cards[id].cost ?? 0
  const search = cardHints[id]?.stackSearchCost
  if (search !== undefined) {
    if (!x.v.runner.deck) return Infinity
    const list = x.v.decklist
    if (!list) return setup + 7
    const { runner, rig, servers } = x.v
    const known = [...runner.hand, ...runner.discard, ...runner.other, ...rig]
    for (const site of servers) for (const host of site.ice) if (host.hosted) known.push(...host.hosted)
    let best = Infinity
    for (const program of Object.keys(list)) {
      if (!supports(program, ice) && program !== 'chromatophores' && program !== 'botulus') continue
      if (known.filter(f => f.id === program).length >= list[program]) continue
      best = Math.min(best, setup + search + encounterInstallCost(x, program, ice, s))
    }
    return best
  }
  if (id === 'chromatophores')
    return setup + price(x, { ...ice, iceTypes: coreIce }, s)
  if (id === 'botulus' && !cardHints[ice.id!]?.fracterOnly && breaksNeeded(ice, s) === 1) return setup
  return setup + breakCost(x, { id, uid: '' }, ice, s)
}

export function heapSwapCost(source: string, program: Face) {
  return Math.max(0, (spec(program).cost ?? 0) - (cardHints[source]?.heapSwapDiscount ?? 0))
}

export function hostedBreakerCost(x: Context, host: Face, ice: Face, s?: Server) {
  if (!x.opponent?.list || !cardHints[host.id!]?.batchPrograms || host.suppressed || host.turnLimits?.[0]?.used)
    return Infinity
  let best = Infinity
  for (const t of host.hosted ?? []) {
    if (t.hostedState !== 'held' || !t.id || !classes[t.id] || !programFits(x.v, t.id)) continue
    best = Math.min(best, encounterInstallCost(x, t.id, ice, s, programPrice(x.v, t.id)))
  }
  return best
}

export function simulchipCost(x: Context, ice: Face, s?: Server) {
  let best = Infinity
  for (const f of x.v.runner.discard) {
    if (!f.id || spec(f)?.type !== 'program') continue
    const setup = heapSwapCost('simulchip', f)
    best = Math.min(best, encounterInstallCost(x, f.id, ice, s, setup))
  }
  return best
}

export function arissanaCost(x: Context, ice: Face, s?: Server) {
  const { identity, hand } = x.v.runner
  if (identity.id !== 'arissana_rocha_nahu_street_artist' || x.m.usedTools?.includes(identity.uid))
    return Infinity
  let best = Infinity
  for (const f of hand)
    if (spec(f)?.type === 'program') best = Math.min(best, encounterInstallCost(x, f.id!, ice, s))
  return best
}

// Both pilots can see installed removal and its available strength reductions.
export function removeIce(x: Context, ice: Face, s: Server, budget: number, pool: BreakPool = breakPool(x)) {
  const { v } = x
  if (cardHints[ice.id!]?.untrashable) return
  const chisel = ice.hosted?.some(f => f.id === 'chisel')
  const crew = v.rig.some(t => !t.suppressed && t.id === 'arruaceiras_crew') && budget >= 2
  if (chisel || crew) {
    // Chisel resolves as the encounter starts. Paid abilities are too late.
    let left = iceStrength(v, ice, s)
    const used: Spend = {}
    for (const t of pool.tools) {
      if (left <= 0 || t.rule.kind !== 'weaken' || !t.rule.onEncounter || !t.uses) continue
      used[t.uid] = 1
      left -= t.rule.amount
    }
    if (chisel && left <= 0) return { cost: 0, clicks: 0, risk: 0.25, damage: 0, used }
    if (crew) {
      for (const t of pool.tools) {
        if (left <= 2 || t.rule.kind !== 'weaken' || t.rule.onEncounter) continue
        const n = Math.min(t.uses, Math.ceil((left - 2) / t.rule.amount))
        used[t.uid] = n
        left -= n * t.rule.amount
      }
      if (left <= 2) return { cost: 2, clicks: 0, risk: 0.3, damage: 0, used }
    }
  }
}

type Passage = {
  cost: number; clicks: number; risk: number; damage: number; used?: Spend
  tags?: number; install?: boolean
}

export function openIce(x: Context, ice: Face, s: Server, clicks: number, budget: number, pool: BreakPool = breakPool(x)): Passage | undefined {
  const { v } = x
  const removal = removeIce(x, ice, s, budget, pool)
  if (removal) return removal
  let install = arissanaCost(x, ice, s)
  if (has(v.rig, 'self_modifying_code'))
    install = Math.min(install, encounterInstallCost(x, 'self_modifying_code', ice, s, 0))
  if (has(v.rig, 'simulchip') && (v.rig.some(f => spec(f).type === 'program') ||
      v.actions.some(a => a.kind === 'ability' && a.id === 'simulchip')))
    install = Math.min(install, simulchipCost(x, ice, s))
  if (x.opponent?.list && !pool.usedHost) {
    for (const t of v.rig) {
      const cost = hostedBreakerCost(x, t, ice, s)
      if (cost <= budget && cost < install) {
        // One console, one paid install. A deeper layer must find
        // another answer until we actually install the breaker.
        pool.usedHost = true
        install = cost
        break
      }
    }
  }
  if (Number.isFinite(install) && install <= budget)
    return { cost: install, clicks: 0, risk: 1, damage: 0, install: true }
  if (!ice.id) return
  // A marked tool can stop the most dangerous subs even if the Runner
  // cannot afford the rest. Include any remaining tax or live stop.
  const partial = x.hard && !cardHints[ice.id]?.fracterOnly &&
    pool.tools.find(t => t.uses && t.rule.target === 'marked' && t.target === ice.uid)
  const effects = partial
    ? [...iceEffects(ice, s)].sort((a, b) => subDanger(b) - subDanger(a)).slice(partial.rule.amount)
    : iceEffects(ice, s)
  const loss = partial && ice.id === 'tocsin' && effects.some(fx => fx?.credit) ? Math.min(2, budget) : 0
  const clickCost = icePreview[ice.id]?.clicks
  if (clickCost) {
    const dangerous = effects.filter(fx => subDanger(fx) >= 9).length
    const n = clickCost * Math.ceil(dangerous / clickCost)
    if (clicks >= n) return { cost: 0, clicks: n, risk: n * 1.2, damage: 0 }
  }
  if (effects.some(fx => subDanger(fx) >= 12 && !(fx?.end === 'unless' && fx.damage))) return
  const damage = effects.reduce((n, fx) => n + (fx?.damagePerTag ? v.runner.tags ?? 0 : fx?.damage ?? 0), 0)
  const tags = effects.filter(fx => fx?.tag).length
  return {
    cost: loss,
    clicks: 0,
    risk: 0.5 * effects.length + 1.1 * damage + (tags && !x.runnerStyle().tags ? 1.8 : 0),
    damage, tags,
  }
}
