import type { BreakDiscount } from '../engine/api.ts'
import { cardHints, hosting, icePreview } from '../registry.ts'
import type { Face } from '../types.ts'
import type { Context } from './context.ts'
import { counters, fracterOnly, iceBlank, strength, visitRig } from './shared.ts'
import { limitedUses } from './specialBreakers.ts'
import { iceTypes } from './breakerClasses.ts'

export function breakerStrength(x: Context, f: Face) {
  return strength(f) + (x.installBoost?.[f.uid] ?? 0) + (x.runBoost?.breaker === f ? x.runBoost.amount : 0)
}

type Tool = { uid: string; rule: BreakDiscount; uses: number; target?: string; strength: number }
export type BreakPool = { tools: Tool[]; limits?: Spend; grip: number; usedHost?: boolean; usedCrew?: string[] }
export type Spend = Record<string, number>

// A known host must be rezzed for the encounter. The counters on a
// blanked program remain visible even though it cannot spend them.
export function suppressesHosted(ice: Face) {
  const id = ice.id ?? ice.seenId
  return !!id && (!!icePreview[id]?.suppressHosted || hosting.noHost.includes(id)) && !iceBlank(ice)
}

// On the Corp's turn a spent counter can return before the next
// attack. Add it once per inventory, never again between two runs.
export function breakGrowth(x: Context, f: Face) {
  const hint = cardHints[f.id!]
  return x.opponent?.list && x.v.side === 'corp' && x.v.active === 'corp' &&
    !x.v.run && hint?.discount?.counter === 'virus' ? hint.virus?.growth ?? 0 : 0
}

// One inventory per route. Keep copies separate so a host, mark or
// one-shot applies only to the instance that can actually pay for it.
export function breakPool(x: Context, grip = x.v.runner.hand.length): BreakPool {
  const tools: Tool[] = []
  function add(f: Face, host?: Face) {
    const rule = cardHints[f.id!]?.discount
    if (!rule || f.facedown || f.suppressed || (rule.gripPump && !x.hard)) return
    if (host && suppressesHosted(host)) return
    const target = rule.target === 'marked'
      ? x.v.choices?.find(c => c.source === f.uid)?.card ?? x.m.marks?.[f.uid]
      : host?.uid
    if (rule.target && !target) return
    const uses = rule.counter ? Math.floor((counters(f, rule.counter) + breakGrowth(x, f)) / (rule.cost ?? 1)) : 1
    if (uses) tools.push({ uid: f.uid, rule, uses, target, strength: breakerStrength(x, f) })
  }
  visitRig(x.v, add)
  const identity = x.v.runner.identity
  if (cardHints[identity.id!]?.discount && !identity.turnLimits?.[0]?.used &&
      !x.m.usedTools?.includes(identity.uid)) add(identity)
  const pool: BreakPool = { tools, grip: Math.max(0, grip) }
  for (const b of x.breakers) {
    const limit = limitedUses(x.v, b)
    if (limit !== undefined) (pool.limits ??= {})[b.uid] = limit
  }
  return pool
}

export function spend(pool: BreakPool, used?: Spend, grip = 0) {
  pool.grip -= grip
  if (used && pool.limits)
    for (const uid in pool.limits) pool.limits[uid] -= used[uid] ?? 0
  if (used) for (const tool of pool.tools) tool.uses -= used[tool.uid] ?? 0
}

export type Layer = {
  ice: Face
  strength: number
  subs: number
  canWeakenOnEncounter: boolean
  limited?: (subs: number, reduction: number) => Quote[]
  price: (subs: number, reduction: number) => number
}
export type Quote = { cost: number; used: Spend; grip: number }

function options(pool: BreakPool, layer: Layer): Quote[] {
  const { ice, strength, subs, price } = layer
  const used: Spend = {}, choices: Quote[] = []
  const eligible = pool.tools.filter(t => t.uses && (!t.target || t.target === ice.uid) &&
    (t.rule.target !== 'host' || !suppressesHosted(ice)) &&
    (!t.rule.subtype || iceTypes(ice).includes(t.rule.subtype)) &&
    (!t.rule.minStrength || strength >= t.rule.minStrength) &&
    (!t.rule.onEncounter || layer.canWeakenOnEncounter) &&
    (t.rule.kind !== 'weaken' || !icePreview[ice.id!]?.cannotLower || iceBlank(ice)) &&
    (t.rule.kind !== 'break' || !fracterOnly(ice)))
  // Count unconditional breaks first so a hosted break can unlock
  // a conditional one regardless of the rig's display order.
  eligible.sort((a, b) => Number(!!a.rule.afterBreak) - Number(!!b.rule.afterBreak))
  function offer(cost: number, grip: number, used: Spend) {
    if (grip > pool.grip) return
    // Enumeration tries zero first. Discard allocations that spend a
    // superset of the same resources for no additional saving.
    if (!choices.some(c => c.cost <= cost && c.grip <= grip && Object.keys(c.used).every(k => c.used[k] <= (used[k] ?? 0))))
      choices.push({ cost, grip, used: { ...used } })
  }
  const broken = ice.subs?.some(s => s.broken)
  function visit(i: number, reduction: number, free: number, conditional: number) {
    if (i === eligible.length) {
      // Poison Vial can follow a paid or free break, never open an encounter.
      const left = Math.max(conditional && !broken && !free ? 1 : 0, subs - free - conditional)
      // Strength lasts for the encounter, so each breaker pays for its
      // pumps once even when it spends multiple counters on this ice.
      let grip = 0
      for (const t of eligible) if (t.rule.gripPump && used[t.uid])
        grip += Math.ceil(Math.max(0, strength - reduction - t.strength) / t.rule.gripPump)
      if (grip > pool.grip) return
      const fee = cardHints[ice.id!]?.gripPerBreak ?? 0
      const limit = fee && !iceBlank(ice) ? Math.min(left, Math.floor((pool.grip - grip) / fee)) : 0
      for (let n = 0; n <= limit; n++) {
        const rows = left - n, total = grip + n * fee
        offer(rows ? price(rows, reduction) : 0, total, used)
        if (rows && layer.limited) for (const q of layer.limited(rows, reduction))
          offer(q.cost, total + q.grip, { ...used, ...q.used })
      }
      return
    }
    const { uid, rule, uses } = eligible[i]
    const weaken = rule.kind === 'weaken'
    const limit = Math.min(uses, Math.ceil(Math.max(0, weaken ? strength - reduction : subs - free - conditional) / rule.amount))
    for (let n = 0; n <= limit; n++) {
      if (n) used[uid] = n
      const amount = n * (rule.allRemaining ? subs : rule.amount)
      visit(i + 1, reduction + (weaken ? amount : 0), free + (!weaken && !rule.afterBreak ? amount : 0),
        conditional + (rule.afterBreak ? amount : 0))
    }
    delete used[uid]
  }
  visit(0, 0, 0, 0)
  return choices
}

// Select the cheapest sequence across known layers. Equal prices favor
// preserving the grip, then conserving activations. Only the current layer's allocation is committed.
export function allocate(pool: BreakPool, layers: Layer[], credits: number): Quote {
  const menus = layers.map(layer => options(pool, layer))
  // Once committed to a run, saving the tool for later only helps if
  // we can get through this encounter on the credits we have left.
  const affordable = menus[0].filter(c => c.cost <= credits)
  if (affordable.length) menus[0] = affordable
  type Route = { cost: number; grip: number; actions: number; choice: Quote }
  const balances = [...pool.tools, ...Object.entries(pool.limits ?? {}).map(([uid, uses]) => ({ uid, uses }))]
  const memo = new Map<string, Route>()
  function solve(i: number, remaining: number[], cards: number) {
    const key = i + ':' + cards + ':' + remaining.join(',')
    const cached = memo.get(key)
    if (cached) return cached
    let best: Route | undefined
    for (const choice of menus[i]) {
      if (choice.grip > cards) continue
      const next = remaining.map((n, k) => n - (choice.used[balances[k].uid] ?? 0))
      if (next.some(n => n < 0)) continue
      const inner = i + 1 < menus.length ? solve(i + 1, next, cards - choice.grip) : undefined
      const cost = choice.cost + (inner?.cost ?? 0)
      const grip = choice.grip + (inner?.grip ?? 0)
      const actions = Object.values(choice.used).reduce((a, b) => a + b, inner?.actions ?? 0)
      if (!best || cost < best.cost || (cost === best.cost &&
          (Number.isFinite(cost) ? grip < best.grip || (grip === best.grip && actions < best.actions)
            : choice.cost < best.choice.cost)))
        best = { cost, grip, actions, choice }
    }
    memo.set(key, best!)
    return best!
  }
  return solve(0, balances.map(t => t.uses), pool.grip).choice
}
