import { freshBreaks, reactiveInstall, type Install } from './runner/reactiveInstall.ts'
import { baseDesign } from '../reboot.ts'
import { nexusCost, tracePassage } from './trace.ts'
import { cards } from '../catalog.ts'
import { iceBreakRestriction } from '../engine/requirements.ts'
import { printedCap } from '../engine/encounterData.ts'
import { allocate, breakPool, breakerStrength, suppressesHosted, type BreakPool, type Layer, type Quote, type Spend } from './breakDiscounts.ts'
import { breakerRates, cardHints, icePreview } from '../registry.ts'
import type { Face, Server, SubEffect, View } from '../types.ts'
import type { Context } from './context.ts'
import { disposableBypass, heapBreakers, limitedUses, localBreakCost, specialCost, stealth, unusedMemory, usesNeeded } from './specialBreakers.ts'
import { programFits, programPrice } from './runner/programs.ts'
import { coreCost, sufferedCore } from './runner/core.ts'
import { counters, fracterOnly, iceBlank, remote, spec, strength, subtypes, threat, visitRig } from './shared.ts'
import { activeBreakers, classes, coreIce, iceTypes, supports } from './breakerClasses.ts'
import { breaksLocked, installDanger, printedToll, runStartIce } from './iceConditions.ts'
export { activeBreakers, classes, iceTypes, supports } from './breakerClasses.ts'

// Both hints and bots estimate prices from public rates and use the
// rules engine's exact quotes in an encounter.
export function firstEncounter(x: Context, ice: Face) {
  const kit = x.v.runner.identity
  const type = cardHints[kit.id!]?.firstEncounterType
  if (!type || kit.suppressed || x.m.usedTools?.includes(kit.uid) || iceTypes(ice).includes(type)) return ice
  return { ...ice, iceTypes: [...iceTypes(ice), type] }
}
export function hostedBypassCost(ice: Face, s: Server) {
  if (bypassBlocked(ice, s) || !ice.hosted?.some(t => t.id === 'physarum_entangler' && !t.suppressed) || suppressesHosted(ice) ||
      iceTypes(ice).includes('barrier') || (!ice.rezzed && cardHints[ice.id!]?.purgeOnRez)) return Infinity
  return ice.subs?.length ?? iceEffects(ice, s).length
}
export function bypassBlocked(ice: Face, s: Server) {
  return (!iceBlank(ice) && icePreview[ice.id!]?.noBypass) ||
    s.root.some(f => f.rezzed && !f.suppressed && cardHints[f.id!]?.noLocalBypass)
}
export function markedBypassCost(x: Context, ice: Face, s: Server) {
  if (!x.v.choices?.some(t => cardHints[t.id!]?.markedBypass && t.card === ice.uid &&
      x.breakers.some(b => b.uid === t.source)) || bypassBlocked(ice, s)) return Infinity
  return ice.subs?.length ?? iceEffects(ice, s, x.v).length
}

// The exact quote is available only when the ice can actually rez.
function rigSubtype(v: View, subtype: string) {
  let present = false
  visitRig(v, f => { if (!f.facedown && spec(f)?.subtypes.includes(subtype)) present = true })
  return present
}

export function iceFee(x: Context, f: Face, s?: Server, firstRez = true, via = '') {
  const modifier = (id?: string) => {
    const rule = id && cardHints[id]?.iceRezModifier
    return rule && (!rule.subtype || iceTypes(f).includes(rule.subtype)) ? rule.amount : 0
  }
  const source = x.v.runSource?.id ?? via
  const printed = spec(f).cost ?? 0
  let cost = printed + modifier(source)
  const identity = x.v.runner.identity
  const tax = firstRez && !identity.suppressed && cardHints[identity.id!]?.firstIceTax
  if (tax && !x.m.usedTools?.includes(identity.uid)) cost += tax
  for (const t of x.v.rig) if (!t.suppressed && !t.facedown) cost += modifier(t.id)
  if (s) for (const ice of s.ice) for (const t of ice.hosted ?? [])
    if (baseDesign(t.id!) === 'rook' && !t.suppressed && !t.facedown) cost += 2
  if (s) for (const t of s.root) if (t.rezzed && !t.suppressed) cost += modifier(t.id)
  if (iceTypes(f).includes('bioroid')) for (const t of x.roots) if (t.rezzed && !t.suppressed)
    cost -= (cardHints[t.id!]?.bioroidDiscountPerClick ?? 0) * x.v.runner.clicks
  if (baseDesign(f.id!) === 'iq') cost += x.v.corp.hand.length
  const h = cardHints[f.id!], discount = h?.rezDiscountIfInstalled
  if (discount && (discount.side === 'runner' ? rigSubtype(x.v, discount.subtype) :
      x.roots.some(t => t.rezzed && spec(t)?.subtypes.includes(discount.subtype)))) cost -= discount.amount
  if (h?.rezPerAdvancement) cost -= h.rezPerAdvancement * counters(f)
  const perIce = h?.discountPerIce
  if (perIce) for (const site of x.v.servers) for (const other of site.ice) {
    if (other.uid === f.uid) continue
    if ('unrezzed' in perIce ? !other.rezzed : other.rezzed && iceTypes(other).includes(perIce.subtype)) cost--
  }
  for (const t of x.v.corp.scored) if (!t.suppressed && cardHints[t.id!]?.scoreExcess?.effect === 'iceDiscount')
    cost -= counters(t, 'agenda')
  return Math.max(0, cost) + (cardHints[source]?.increaseRunRez === 'double' ? printed : 0)
}

const iceActivations = (ice: Face, n: number) => Math.ceil(n / (icePreview[ice.id!]?.batch ?? 1))

export function iceClicks(ice: Face, n = 1, v?: View) {
  const price = iceBlank(ice) ? undefined : icePreview[ice.id!]?.clicks
  if (price !== undefined && !v?.choices?.some(t => {
    const subtype = cardHints[t.id]?.rezLockClicks
    return subtype && iceTypes(ice).includes(subtype)
  })) return price * iceActivations(ice, n)
}

export const remaining = (ice: Face) => ice.subs?.filter((t) => !t.broken && !t.fired)

const encounterLoss = new WeakMap<View, number>()
export function iceStrength(v: View, ice: Face, s?: Server) {
  let base = baseIceStrength(v, ice, s)
  // Once the encounter starts, the projected strength already
  // includes these effects. Apply them only to future encounters.
  if (v.run?.phase === 'encounter-ice' && v.run.ice === ice.uid ||
      !iceBlank(ice) && icePreview[ice.id!]?.cannotLower) return base
  // A face-down host acquires its strength only when a print is sampled.
  if (!ice.rezzed && ice.strength === undefined && ice.hosted && !suppressesHosted(ice))
    for (const t of ice.hosted) if (!t.suppressed && cardHints[t.id!]?.virus?.weakensIce)
      base -= counters(t, 'virus')
  let loss = encounterLoss.get(v)
  if (loss === undefined) {
    loss = v.rig.reduce((n, t) => n + (t.facedown || t.suppressed ? 0 : cardHints[t.id!]?.encounterStrengthLoss ?? 0), 0)
    encounterLoss.set(v, loss)
  }
  return base - loss
}

export function baseIceStrength(v: View, ice: Face, s?: Server) {
  if (!ice.rezzed && ice.id === 'palisade' && s && remote(s)) return 4
  if (!ice.rezzed && ice.id === 'pharos' && counters(ice) >= 3) return 10
  if (ice.id === 'sandstone' && !v.run) return strength(ice) - 1
  let base = strength(ice)
  if (ice.id === 'quicksand' && !iceBlank(ice) && v.run?.ice !== ice.uid) return base + 1
  if (ice.strength !== undefined || ice.rezzed || iceBlank(ice)) return base
  if (s) for (const t of s.root) if (t.rezzed && !t.suppressed) base += cardHints[t.id!]?.rootStrength ?? 0
  const group = !v.corp.identity.suppressed && cardHints[v.corp.identity.id!]?.subtypeStrength
  if (group && spec(ice)?.subtypes.includes(group.subtype)) base += group.amount
  const bonus = cardHints[ice.id!]?.strengthIfRig
  if (bonus && rigSubtype(v, bonus.subtype)) base += bonus.amount
  switch (baseDesign(ice.id!)) {
    case 'reboot_dark_pool': return base + Math.floor(Math.max(0, v.corp.credits - (spec(ice).cost ?? 0)) / 10)
    case 'ice_wall':
    case 'hadrians_wall':
    case 'fire_wall':
    case 'shadow': return base + counters(ice)
    case 'surveyor': return base + 2 * (s?.ice.length ?? 1)
    case 'seidr_adaptive_barrier': return base + (s?.ice.length ?? 1)
    case 'iq': return base + v.corp.hand.length
    case 'wraparound': return base + (activeBreakers(v).some(t => spec(t).subtypes.includes('fracter')) ? 0 : 7)
    case 'resistor': return base + (v.runner.tags ?? 0)
    case 'curtain_wall': return base + (s?.ice.at(-1)?.uid === ice.uid ? 4 : 0)
    case 'turing': return base + (s && remote(s) ? 3 : 0)
    case 'meru_mati': return base + (s?.id === 'hq' ? 3 : 0)
    case 'gutenberg': return base + (s?.id === 'rd' ? 3 : 0)
    case 'crick': return base + (s?.id === 'archives' ? 3 : 0)
    default: return base
  }
}

// Hypothetical installs have printed strength. Installed breakers carry
// their current strength on the public face, including these modifiers.
function installBonus(x: Context, id: string) {
  if (cardHints[id]?.coreStrength) return coreCost(id) + (x.opponent?.list ? sufferedCore(x.v.runner) : 0)
  if (id === 'reboot_darwin') return 1
  if (cardHints[id]?.infectToBreak) return x.v.rig.filter(f => f.id === 'reboot_vipaka' && !f.suppressed && !f.facedown).length
  switch (baseDesign(id)) {
    case 'adept':
    case 'sage':
    case 'savant': return unusedMemory(x.v, id)
    case 'maven': return x.v.rig.filter(t => spec(t)?.type === 'program').length + 1
    case 'cradle': return -Math.max(0, x.v.runner.hand.length - 1)
    case 'spike':
    case 'shiv':
    case 'crowbar': return x.breakers.length + 1
    case 'gauss': return 3
    case 'living_mural': return threat(x.v) >= 4 ? 3 : 0
    case 'shibboleth': return threat(x.v) >= 4 ? -2 : 0
    case 'rising_tide': return x.v.runner.discard.filter((t) => classes[t.id || ''] === 'barrier').length
    case 'echelon': return x.breakers.length
    default: return 0
  }
}

const harmless: SubEffect = { safeToFire: true }

// A printed row consisting solely of click loss has no effect once
// the Runner has spent the last click. Never infer this for a new row.
function idleRows(ice: Face, v?: View) {
  if (v?.runner.clicks === 0 && (v.side === 'runner' || v.run)) return cardHints[ice.id!]?.clickLossOnly
}

// Use live subroutines whenever possible. They include effects added by
// other cards and can differ even for two copies of the same ice.
export function rowEffect(ice: Face, i: number, v?: View) {
  const sub = ice.subs![i], fx = sub.subEffect
  if (!fx && !sub.granted) {
    const idle = idleRows(ice, v)
    if (idle?.length === ice.subs!.length && idle[i] && !ice.subs!.some(row => row.granted)) return harmless
  }
  // Older projections omit safety. A pure self-trash may appear
  // alongside a variable number of stops. An unmarked reward is
  // identifiable only if all the printed effects still match.
  if (!sub.granted && !fx?.safeToFire && (!fx || fx.selfTrash)) {
    const preview = icePreview[ice.id!]?.subs
    if (fx?.selfTrash && Object.keys(fx).length === 1) {
      const matching = preview?.filter(p => p.selfTrash)
      if (matching?.length === 1 && matching[0].safeToFire) return matching[0]
    }
    if (!fx && preview?.some(p => p.safeToFire)) {
      const printed = ice.subs!.filter(t => !t.granted)
      const reward = preview[printed.indexOf(sub)]
      if (reward?.safeToFire && printed.length === preview.length &&
          printed.every((row, j) => {
            const { safeToFire, runnerGain, ...expected } = preview[j]
            const { safeToFire: _, runnerGain: _gain, ...actual } = row.subEffect ?? {}
            return (safeToFire || Object.keys(expected).length > 0) &&
              JSON.stringify(actual) === JSON.stringify(expected)
          })) return reward
    }
  }
  // A saved view can predate the payment lock or Corp install hints.
  if (!fx && !sub.granted) {
    const printed = icePreview[ice.id!]?.subs
    if (printed?.length === ice.subs!.length && (printed[i].noSpend ||
        printed[i].installFrom && !iceBlank(ice) && !ice.subs!.some(t => t.granted))) return printed[i]
  }
  // Older views marked both Corp gains and Runner losses as credit
  // effects. Recover the amount only for a matching printed layout.
  if (fx?.credit && fx.creditLoss === undefined && !fx.replacement && !sub.granted) {
    const printed = icePreview[ice.id!]?.subs
    if (printed?.length === ice.subs!.length && printed[i].creditLoss)
      return { ...fx, creditLoss: printed[i].creditLoss }
  }
  return fx
}

function currentEffects(ice: Face, s?: Server, v?: View) {
  if (ice.rezzed && ice.subs) {
    const effects: (SubEffect | undefined)[] = []
    ice.subs.forEach((sub, i) => {
      if (!sub.broken && !sub.fired) effects.push(rowEffect(ice, i, v))
    })
    return effects
  }
  const preview = icePreview[ice.id ?? '']?.subs ?? []
  // A printed example isn't a live row. Some early Weyland ice has
  // no subroutines at all on the approach that first rezzes it.
  if (['tyrant', 'woodcutter', 'salvage', 'swarm'].includes(baseDesign(ice.id!)))
    return Array<SubEffect | undefined>(counters(ice)).fill(preview[0])
  if (ice.id === 'winchester' && s?.id !== 'hq') return preview.slice(0, 2)
  const idle = idleRows(ice, v)
  return idle?.length === preview.length ? preview.map((fx, i) => idle[i] ? harmless : fx) : preview
}

// Before an encounter, include the stops its trigger would add.
// During the encounter, the live rows already include those grants.
export function iceEffects(ice: Face, s?: Server, v?: View) {
  const rows = currentEffects(ice, s, v)
  const type = icePreview[ice.id!]?.copySubtype
  if (v && type && rows.some(fx => fx?.copySub)) {
    // Estimate only directly copyable rows from public, active ice.
    // Never follow another copy arrow recursively.
    const score = (fx?: SubEffect) => (fx?.damage ?? 0) > v.runner.hand.length ? 20 : subDanger(fx)
    let best: SubEffect | undefined
    for (const site of v.servers) for (const t of site.ice) {
      if (!t.rezzed || t.uid === ice.uid || !spec(t)?.subtypes.includes(type)) continue
      for (const row of t.subs ?? []) if (!row.subEffect?.copySub && score(row.subEffect) > score(best))
        best = row.subEffect
    }
    if (best) return rows.map(row => row?.copySub ? best : row)
  }
  if (v && !iceBlank(ice) && !ice.rezzed) {
    switch (baseDesign(ice.id!)) {
      case 'reboot_waldemar_1_0': {
        let n = 1 // Waldemar counts itself after rez.
        for (const site of v.servers) for (const other of site.ice)
          if (other.uid !== ice.uid && other.rezzed && spec(other)?.subtypes.includes('bioroid')) n++
        return Array<SubEffect>(Math.min(6, n)).fill({ end: 'run' })
      }
      case 'hive': return rows.slice(0, Math.max(0, 5 - v.corp.points))
      case 'ashigaru': return Array<SubEffect>(v.corp.hand.length).fill({ end: 'run' })
      case 'tour_guide': {
        let n = 0
        for (const site of v.servers)
          for (const root of site.root) if (root.rezzed && spec(root)?.type === 'asset') n++
        return Array<SubEffect>(n).fill({ end: 'run' })
      }
    }
  }
  // Komainu has no printed rows, even on its rezzed face. Its
  // encounter trigger grants one for each card currently in grip.
  if (baseDesign(ice.id!) === 'komainu' && v && !iceBlank(ice) &&
      (v.run?.ice !== ice.uid || v.run.phase === 'approach-ice'))
    return Array<SubEffect>(v.runner.hand.length).fill({ damage: 1 })
  const threshold = cardHints[ice.id!]?.stopPerTagAtThreat
  if (!v?.runner.tags || threshold === undefined || iceBlank(ice) || threat(v) < threshold ||
      (v.run?.ice === ice.uid && v.run.phase !== 'approach-ice')) return rows
  return [...rows, ...Array<SubEffect>(v.runner.tags).fill({ end: 'run' })]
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

// A batch or a second breaker can't exceed the printed limit. Reserve
// those breaks for the same dangerous rows the live picker prioritizes.
// Granted subroutines can be broken separately, even after the last one.
function forcedEffects(ice: Face, s?: Server, v?: View) {
  const preview = icePreview[ice.id!]
  if (!preview?.printedCap || iceBlank(ice)) return
  let left = printedCap(preview.printedCap, s?.id, counters(ice))
  if (left === Infinity) return
  const rows: (SubEffect | undefined)[] = []
  if (ice.rezzed && ice.subs) {
    ice.subs.forEach((sub, i) => {
      if (sub.granted) return
      if (sub.broken) left--
      else if (!sub.fired) rows.push(rowEffect(ice, i, v))
    })
  } else rows.push(...currentEffects(ice, s, v))
  return rows.sort((a, b) => subDanger(b) - subDanger(a)).slice(Math.max(0, left))
}

export function breaksNeeded(ice: Face, s?: Server, v?: View) {
  const list = iceEffects(ice, s, v)
  const forced = forcedEffects(ice, s, v)
  let n = 0
  for (const fx of list) if (!fx?.safeToFire) n++
  if (forced) for (const fx of forced) if (!fx?.safeToFire) n--
  return n
}

// Pay from run funding first. Losses can only empty the regular pool
// remaining at this step, never consume hosted or bad publicity credits.
export function poolDrain(loss: number, cash: number, funding: number, paid: number) {
  return Math.min(loss, Math.max(0, cash - Math.max(0, paid - funding)))
}

// Whitespace checks the regular pool after its first subroutine takes three.
export const whitespaceLoss = (cash: number) => cash - 3 > 6 ? 3 : Infinity

// Loss on encounter precedes breaking. A spent advancement no longer
// threatens the next run.
export const encounterFee = (ice: Face) => ice.id === 'tollbooth' && !iceBlank(ice) ? 3 : 0

export function encounterDrain(ice: Face) {
  if (iceBlank(ice) || encounterFee(ice)) return 0
  const optional = cardHints[ice.id!]?.optional
  if (optional?.kind === 'drain' && counters(ice)) return optional.amount
  return icePreview[ice.id!]?.encounterLoss ?? 0
}

const creditLoss = (effects: (SubEffect | undefined)[]) =>
  effects.reduce((n, fx) => n + (fx?.creditLoss ?? 0), 0)

// Loss from the credit pool is separate from the activation price.
// It can leave the Runner broke without preventing this break.
export function breakDrain(ice: Face, s: Server) {
  if (ice.id === 'gold_farmer' && !iceBlank(ice))
    return remaining(ice)?.filter(sub => !sub.granted).length ?? icePreview[ice.id].subs.length
  const forced = forcedEffects(ice, s)
  return forced ? creditLoss(forced) : 0
}

// Gold Farmer resolves each break before the next paid activation.
// With an ordinary single-row breaker, its first loss is mandatory
// unless the entire price can come from protected run credits.
export function breakReserve(x: Context, ice: Face, s: Server, via: string, quote: Quote) {
  if (ice.id !== 'gold_farmer' || breakDrain(ice, s) < 2 || !quote.cost || Object.keys(quote.used).length)
    return 0
  const batch = x.breakers.some(b => activationCost(x, b, ice, 2, s, via) === quote.cost &&
    activationCost(x, b, ice, 1, s, via) === quote.cost)
  return batch ? 0 : 1
}

export function breakCost(x: Context, b: Face, ice: Face, s?: Server, via = '', rows = breaksNeeded(ice, s, x.v)) {
  return activationCost(x, b, ice, rows, s, via)
}

// Count direct hits only up to a possible exit, change of grip or
// unpriced effect. The same estimate applies to a forced encounter.
export function lethalSubs(ice: Face, site: Server, v: View) {
  let grip = v.runner.hand.length
  for (const row of iceEffects(ice, site, v)) {
    if (!row || row.end || row.selfTrash || row.returnToGrip || row.copySub || row.runnerGain) break
    grip -= row.damage ?? 0
    if (grip < 0) return true
  }
  return false
}

function activationCost(x: Context, b: Face, ice: Face, n: number, s?: Server, via = '', reduction = 0,
  payment?: 'power' | 'credits'): number {
  const { v } = x, id = b.id || ''
  if (!ice.id || !classes[id] || !supports(id, ice)) return Infinity
  if (!n) return 0
  const fresh = b.strength === undefined
  if (breaksLocked(x, ice, b) || (s && b.blockedServers?.includes(remote(s) ? 'remote' : s.id))) return Infinity
  const rates = breakerRates[id]
  if (rates?.target === 'marked' && !s?.marked) return Infinity
  // A projected install can lack a displayed strength and still be
  // bound to one host, or waiting for a separate action to acquire one.
  const installed = !fresh || b.installedThisTurn
  if (rates?.target === 'hostServer' && installed) {
    const host = s?.ice.find(t => t.hosted?.includes(b))
    if (!host || ((host.rezzed || host.uid === ice.uid) && suppressesHosted(host))) return Infinity
  }
  if (rates?.target === 'trojan' && !ice.hosted?.some(t => spec(t)?.subtypes.includes('trojan'))) return Infinity
  if (rates?.target === 'host' && installed && !ice.hosted?.some(t => t.uid === b.uid) && id !== 'ika') return Infinity
  if (rates?.target === 'host' && suppressesHosted(ice)) return Infinity
  if (rates?.target === 'central' && s && remote(s)) return Infinity
  if (rates?.target === 'chosenServer' && s) {
    const chosen = v.choices?.find(t => t.source === b.uid)?.server
    if (chosen && s.id !== chosen) return Infinity
  }
  if (s && (rates?.target === 'outermost' || rates?.target === 'innermost') &&
      ice.uid !== s.ice.at(rates.target === 'outermost' ? -1 : 0)?.uid) return Infinity
  if (cardHints[id]?.declaredIceTypes) {
    const chosen = v.choices?.find(t => t.source === b.uid)?.value
    if (chosen && !iceTypes(ice).includes(chosen.toLowerCase())) return Infinity
  }
  let base = fresh ? installBonus(x, id) : 0
  const hint = cardHints[id]
  if (hint?.eventStrength && (!v.run || fresh) && cards[via || v.runSource?.id || '']?.subtypes.includes('run'))
    base += hint.eventStrength
  const mark = hint?.infectToBreak && !counters(ice, 'virus') ? hint.infectToBreak : 0
  if (mark && !icePreview[ice.id!]?.cannotLower)
    reduction += v.rig.filter(t => t.id === 'reboot_spite' && !t.facedown && !t.suppressed).length
  if (id === 'berserker' && v.run?.ice !== ice.uid) base += iceEffects(ice, s, v).length
  if (id === 'nanotk' && !v.run) base += s?.ice.length ?? 0
  const required = iceStrength(v, ice, s) - reduction
  const current = breakerStrength(x, b)
  const diff = Math.max(0, required - current - base)
  if (rates?.target === 'equal') return fresh && required >= current
    ? diff + n : required === current ? n : Infinity
  if (rates?.target === 'zero') return diff + Math.max(0, required) + 3 * n
  // A successful Eater run still supports replacement effects, but
  // cannot deliver an ordinary breach or steal.
  if (cardHints[id]?.blocksAccessOnBreak && !cardHints[via]?.skipsCentralAccess &&
      !cardHints[via]?.breachDrain && cardHints[via]?.replaceBreach !== 'creditsForDrain' &&
      !['keyhole', 'security_testing', 'singularity', 'wanton_destruction', 'apocalypse'].includes(via))
    return Infinity
  if (hint?.powerBreakTypes) {
    const power = hint.powerBreakTypes.types.some(t => spec(ice).subtypes.includes(t)) && n <= limitedUses(v, b)!
    if (power && payment !== 'credits') return diff ? Math.ceil(diff / rates.boost!) * rates.fee! : 0
    if (payment === 'power' || !iceTypes(ice).includes(classes[id])) return Infinity
  }
  const special = hint?.powerBreakTypes ? undefined : specialCost(v, b, n, diff, s)
  if (special !== undefined) return special
  const emblems = counters(b, 'power')
  const virus = counters(b, 'virus')
  const barrier = iceTypes(ice).includes('barrier')
  // Non-credit or variable abilities need seat-visible estimates below.
  // An unknown rate must never turn into a free break.
  let { cost = Infinity, batch = 0, boost = 0, fee = Infinity } = rates ?? {}
  const rule = cardHints[id]?.discount
  if (rule?.gripPump && rule.counter)
    return counters(b, rule.counter) * rule.amount >= n && Math.ceil(diff / rule.gripPump) <= v.runner.hand.length ? 0 : Infinity
  switch (baseDesign(id)) {
    case 'endless_hunger':
      return diff || iceEffects(ice, s, v).some(t => t?.end !== 'run') ? Infinity : 0
    case 'baba_yaga':
      return Math.min(...(b.hosted ?? []).filter(t => t.id !== id).map(t =>
        activationCost(x, { ...t, strength: current }, ice, n, s, via, reduction)))
    case 'savant':
      if (!iceTypes(ice).includes('code gate')) batch = 1
      break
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
    case 'slap_vandal':
      batch = cost = 1
      if (n > 1 || (!fresh && !ice.hosted?.includes(b))) return Infinity
      break
  }
  if (!batch || (diff && !boost)) return Infinity
  const pump = diff ? fee * Math.ceil(diff / boost) : 0
  if (pump && ['penrose', 'afterimage', 'corsair'].includes(id) && stealth(v, b) < pump) return Infinity
  const paint = (id === 'laamb' || id === 'engolo') && !iceTypes(ice).includes(classes[id])
  const attach = id === 'ika' && !ice.hosted?.some(t => t.uid === b.uid)
  cost += localBreakCost(s)
  return mark + (paint || attach ? 2 : 0) + pump + Math.ceil(n / batch) * cost
}
function iceBreakFee(v: View, ice: Face, n: number) {
  const preview = icePreview[ice.id!]
  if (preview?.credits === undefined || iceBlank(ice) || iceBreakRestriction(v, preview.restriction)) return Infinity
  return preview.credits * iceActivations(ice, n)
}

function paidCost(x: Context, ice: Face, n: number, s?: Server, via = '', reduction = 0, allocating = false) {
  if (!ice.id) return Infinity
  if (!n) return 0
  let cheapest = iceBreakFee(x.v, ice, n)
  if (ice.id === 'pop_up_window' || ice.id === 'endless_eula') cheapest = Math.min(cheapest, n)
  for (const b of x.breakers) {
    // The allocator already accounts for the breaker's counters and grip.
    if (allocating && !cardHints[b.id!]?.powerBreakTypes &&
        (cardHints[b.id!]?.discount?.gripPump || limitedUses(x.v, b) !== undefined)) continue
    cheapest = Math.min(cheapest, activationCost(x, b, ice, n, s, via, reduction, allocating ? 'credits' : undefined))
  }
  return cheapest
}

const needed = (x: Context, ice: Face, s?: Server) =>
  ice.id === 'n_pot' ? livePotSubs(x.v, ice) : breaksNeeded(ice, s, x.v)

// Standalone quotes don't assume strength changes. A complete route
// uses planBreak so it cannot reuse these resources on the next layer.
export function price(x: Context, ice: Face, s?: Server, via = '') {
  if (!ice.id || breaksLocked(x, ice)) return Infinity
  const n = needed(x, ice, s)
  const fee = cardHints[ice.id]?.gripPerBreak
  if (fee && !iceBlank(ice) && fee * n <= x.v.runner.hand.length) return 0
  if (!fracterOnly(ice)) {
    let free = 0
    for (const { rule, uses, target } of breakPool(x).tools) {
      if (rule.subtype && !iceTypes(ice).includes(rule.subtype) ||
          rule.minStrength && iceStrength(x.v, ice, s) < rule.minStrength) continue
      if (rule.kind === 'break' && !rule.gripPump && !rule.afterBreak && (!target || target === ice.uid))
        free += rule.amount * uses
    }
    if (free >= n) return 0
  }
  return paidCost(x, ice, n, s, via)
}

// Following the ice we are encountering moves a known inner stop
// behind the Runner. Only pay for swaps cheaper than that encounter.
export function inwardSwap(x: Context, ice: Face, inner: Face | undefined, s: Server, via = '', pool?: BreakPool) {
  if (!inner?.rezzed || !ice.rezzed) return
  const mover = x.v.rig.find(t => !t.suppressed && !t.facedown && cardHints[t.id!]?.swapEncounter)
  const rule = mover && cardHints[mover.id!]?.swapEncounter
  if (rule && iceTypes(ice).includes(rule.subtype) && iceEffects(inner, s, x.v).some(t => t?.end === 'run') &&
      planBreak(x, inner, s, via, pool).cost + encounterFee(inner) > rule.cost) return rule.cost
}

export function planBreak(
  x: Context, ice: Face, s: Server, via = '', pool = breakPool(x),
  { rezBudget = Infinity, credits = Infinity, rows }: { rezBudget?: number; credits?: number; rows?: number } = {},
): Quote {
  if (breaksLocked(x, ice)) return { cost: Infinity, grip: 0, used: {} }
  if (!pool.tools.length && !pool.limits && !cardHints[ice.id!]?.gripPerBreak)
    return { cost: paidCost(x, ice, rows ?? needed(x, ice, s), s, via), grip: 0, used: {} }
  if (!x.hard) return { cost: price(x, ice, s, via), grip: 0, used: {} }
  if (!ice.id) return { cost: Infinity, grip: 0, used: {} }
  const layers: Layer[] = []
  function add(f: Face) {
    layers.push({
      ice: f, strength: iceStrength(x.v, f, s), subs: f === ice && rows !== undefined ? rows : needed(x, f, s),
      canWeakenOnEncounter: f.uid !== x.v.run?.ice || x.v.phase !== 'encounter-ice' ||
        !!cardHints[x.v.focus?.id ?? '']?.discount?.onEncounter,
      limited: !pool.limits ? undefined : (n, reduction) => {
        const choices: Quote[] = []
        for (const b of x.breakers) {
          if (!pool.limits![b.uid]) continue
          // After an Overmind break, the implants can pay one credit
          // per subsequent row. Keep this option alongside paying
          // with counters so later ice can use the saved counters.
          const support = baseDesign(b.id!) === 'overmind' && n > 1 &&
            x.v.rig.find(t => cardHints[t.id!]?.followUpBreakCost !== undefined && !t.suppressed && !t.facedown)
          if (support) {
            const first = activationCost(x, b, f, 1, s, via, reduction)
            if (Number.isFinite(first)) choices.push({ cost: first + (n - 1) * cardHints[support.id!]!.followUpBreakCost!, grip: 0, used: { [b.uid]: 1 } })
          }
          const cost = activationCost(x, b, f, n, s, via, reduction, 'power')
          if (!Number.isFinite(cost)) continue
          const uses = usesNeeded(b.id!, n, Math.max(0, iceStrength(x.v, f, s) - reduction - breakerStrength(x, b)))
          if (uses <= pool.limits![b.uid]) choices.push({
            cost, grip: baseDesign(b.id!) === 'faust' ? uses : 0, used: { [b.uid]: uses },
          })
        }
        return choices
      },
      price: (n, reduction) => paidCost(x, f, n, s, via, reduction, true),
    })
  }
  add(ice)
  for (let i = s.ice.findIndex(t => t.uid === ice.uid) - 1; i >= 0; i--) {
    const layer = s.ice[i]
    if (!layer.rezzed) {
      // Even with an open deck list, the Runner cannot identify a
      // particular facedown copy. Only the Corp can quote its rez cost.
      if (x.v.side !== 'corp') continue
      const fee = x.opponent?.list ? iceFee(x, layer, s) : spec(layer)?.cost ?? 0
      if (fee > rezBudget) continue
      rezBudget -= fee
    }
    add(x.v.run ? layer : runStartIce(layer, via))
  }
  return allocate(pool, layers, credits)
}

export function subDanger(fx?: SubEffect): number {
  if (fx?.safeToFire) return -3
  if (fx?.end || fx?.noSteal) return 14
  if (fx?.core || fx?.trash) return 12
  if (fx?.returnToGrip || fx?.noSpend) return 11
  if (fx?.damage || fx?.damagePerTag || fx?.tag) return 9
  if (fx?.selfTrash) return -2
  if (fx?.credit) return 4
  return 1
}

export function breakPriority(x: Context, site: Server, fx?: SubEffect) {
  return fx?.installFrom ? Math.max(subDanger(fx), installDanger(x, site, fx)) : subDanger(fx)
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
  if ((id === 'botulus' || id === 'chromatophores') && suppressesHosted(ice)) return Infinity
  if (id === 'chromatophores')
    return setup + price(x, { ...ice, iceTypes: coreIce }, s)
  if (id === 'botulus' && !fracterOnly(ice) && breaksNeeded(ice, s) === 1) return setup
  if (!classes[id] && freshBreaks(x, { id, uid: '' }, ice, s)) return setup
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

export function heapEncounterCost(x: Context, ice: Face, s: Server) {
  let best = Infinity
  for (const f of x.v.runner.discard) {
    if (!f.id || !heapBreakers.has(f.id) || !programFits(x.v, f.id)) continue
    best = Math.min(best, encounterInstallCost(x, f.id, ice, s, programPrice(x.v, f.id)))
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
  if (cardHints[ice.id!]?.untrashable && !iceBlank(ice)) return
  const hosted = ice.hosted && !suppressesHosted(ice) ? ice.hosted : undefined
  const atStart = hosted?.some(f => !f.suppressed && cardHints[f.id!]?.virus?.trashAtZero === 'encounter')
  const crew = budget < 2 ? [] : v.rig.filter(t => t.id === 'arruaceiras_crew' &&
    !t.suppressed && !t.facedown && !pool.usedCrew?.includes(t.uid))
  const immediate = hosted?.some(f => !f.suppressed && cardHints[f.id!]?.virus?.trashAtZero === 'immediate')
  if (atStart || immediate || crew.length) {
    // Chisel resolves as the encounter starts. Paid abilities are too late.
    let left = iceStrength(v, ice, s)
    const used: Spend = {}
    for (const t of pool.tools) {
      if (left <= 0 || t.rule.kind !== 'weaken' || !t.rule.onEncounter || !t.uses) continue
      used[t.uid] = 1
      left -= t.rule.amount
    }
    if (atStart && left <= 0) return { cost: 0, clicks: 0, risk: 0.25, damage: 0, used }
    if (immediate) {
      const weakens = { ...used }
      let target = left
      for (const t of pool.tools) {
        if (target <= 0 || t.rule.kind !== 'weaken' || t.rule.onEncounter) continue
        const n = Math.min(t.uses, Math.ceil(target / t.rule.amount))
        weakens[t.uid] = n
        target -= n * t.rule.amount
      }
      if (target <= 0) return { cost: 0, clicks: 0, risk: 0.25, damage: 0, used: weakens }
    }
    if (crew.length) {
      const fresh = crew.find(t => !t.turnLimits?.[0]?.used || v.active === 'corp' && !v.run)
      const reduction = fresh ? 2 : 0
      for (const t of pool.tools) {
        if (left <= reduction || t.rule.kind !== 'weaken' || t.rule.onEncounter) continue
        const n = Math.min(t.uses, Math.ceil((left - reduction) / t.rule.amount))
        used[t.uid] = n
        left -= n * t.rule.amount
      }
      if (left <= reduction) {
        const source = left > 0 ? fresh! : crew.find(t => t.turnLimits?.[0]?.used) ?? crew[0]
        ;(pool.usedCrew ??= []).push(source.uid)
        return { cost: 2, clicks: 0, risk: 0.3, damage: 0, tags: Number(left > 0), used }
      }
    }
  }
}

type Passage = {
  installRisk?: number
  installable?: Set<string>
  restore?: SubEffect
  cost: number; clicks: number; risk: number; damage: number; used?: Spend
  tags?: number; install?: boolean; drain?: number; damageToll?: number; noSpend?: boolean
  fetched?: Install
  removed?: boolean
  traceReserve?: number; traceBank?: number
}

export function openIce(x: Context, ice: Face, s: Server, clicks: number, budget: number, pool: BreakPool = breakPool(x), bank = x.v.corp.credits): Passage | undefined {
  const { v } = x
  const removal = removeIce(x, ice, s, budget, pool)
  if (removal) return { ...removal, removed: true }
  const femme = markedBypassCost(x, ice, s)
  if (Number.isFinite(femme) && femme <= budget) return { cost: femme, clicks: 0, risk: 0, damage: 0 }
  const nexus = v.rig.find(t => t.id === 'security_nexus' && !t.facedown && !t.suppressed &&
    !pool.usedCrew?.includes(t.uid) && !x.m.usedTools?.includes(t.uid))
  if (nexus && !bypassBlocked(ice, s)) {
    const cost = nexusCost(v, budget - (v.run?.credits ?? 0))
    if (Number.isFinite(cost)) {
      ;(pool.usedCrew ??= []).push(nexus.uid)
      return { cost, clicks: 0, risk: 1, damage: 0 }
    }
  }
  if (ice.id === 'turing' && clicks >= 3) return { cost: 0, clicks: 3, risk: 3.6, damage: 0 }
  if (!pool.usedHost && x.breakers.some(b => disposableBypass.has(b.id!) && supports(b.id!, ice)) && !bypassBlocked(ice, s)) {
    pool.usedHost = true
    return { cost: 0, clicks: 0, risk: 3, damage: 0 }
  }
  let install = Math.min(arissanaCost(x, ice, s), heapEncounterCost(x, ice, s))
  const trackInstalls = x.opponent?.list && v.side === 'runner'
  if (!trackInstalls && v.rig.some(t => t.id === 'self_modifying_code' && !t.facedown && !t.suppressed))
    install = Math.min(install, encounterInstallCost(x, 'self_modifying_code', ice, s, 0))
  if (v.rig.some(f => f.id === 'simulchip' && !f.facedown) && (v.rig.some(f => !f.facedown && spec(f)?.type === 'program') ||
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
  const toll = printedToll(x, ice, clicks)
  if (trackInstalls) {
    let best
    for (const t of v.rig) {
      const answer = reactiveInstall(x, t, ice, s, pool)
      if (!answer || answer.cost > budget || answer.cost >= install ||
          toll && toll.cost <= budget && toll.cost + toll.risk < answer.cost) continue
      if (!best || answer.cost < best.cost) best = answer
    }
    if (best) {
      ;(pool.usedCrew ??= []).push(best.source.uid, best.target.uid)
      if (best.tool?.uses) pool.tools.push(best.tool)
      return { cost: best.cost, clicks: 0, risk: 1, damage: 0, fetched: best, used: best.used,
        drain: best.removal ? 0 : breakDrain(ice, s) }
    }
  }
  if (toll && toll.cost <= budget && toll.cost + toll.risk < install) return toll
  if (Number.isFinite(install) && install <= budget)
    return { cost: install, clicks: 0, risk: 1, damage: 0, install: true, drain: breakDrain(ice, s) }
  if (!ice.id) return
  // A marked tool can stop the most dangerous subs even if the Runner
  // cannot afford the rest. Include any remaining tax or live stop.
  const traced = x.opponent?.list && v.side === 'runner' && cardHints[ice.id]?.traceStop
  if (breaksLocked(x, ice))
    return traced ? tracePassage(v, s, ice, iceEffects(ice, s, v).length, clicks, bank, budget) : undefined
  const partial = x.hard && !fracterOnly(ice) &&
    pool.tools.find(t => t.uses && t.rule.target === 'marked' && t.target === ice.uid)
  const priority = (fx?: SubEffect) => breakPriority(x, s, fx)
  let effects = partial
    ? [...iceEffects(ice, s, v)].sort((a, b) => priority(b) - priority(a)).slice(partial.rule.amount)
    : iceEffects(ice, s, v)
  function installs(rows: typeof effects) {
    let installRisk = 0, installable: Set<string> | undefined
    let restore: SubEffect | undefined
    for (const fx of rows) if (fx?.installFrom) {
      const risk = installDanger(x, s, fx, installable ??= new Set())
      if (risk) restore = installRisk ? undefined : fx
      installRisk = Math.max(installRisk, risk)
    }
    // An unknown earlier row might have drawn or discarded new targets.
    if (restore && rows.some(fx => !fx?.installFrom && !fx?.safeToFire)) restore = undefined
    return { installRisk, installable, restore }
  }
  if (iceClicks(ice, 1, v)) {
    const dangerous = effects.filter(fx => priority(fx) >= 9).length
    const unpriced = effects.some(fx => fx?.installFrom && installDanger(x, s, fx) === 1) ? 1 : 0
    const n = iceClicks(ice, dangerous)!
    // A single remaining counter needn't cover the entire bioroid.
    // Price the other rows in clicks and debit the same tool inventory
    // used on the inner ice. Don't charge a marked break twice.
    if (x.hard && !partial && dangerous > 1 && clicks &&
        pool.tools.some(t => t.uses && t.rule.kind === 'break')) {
      const quote = allocate({ ...pool, grip: 0 }, [{
        ice, strength: iceStrength(v, ice, s), subs: dangerous,
        canWeakenOnEncounter: false, price: rows => iceClicks(ice, rows)!,
      }], clicks)
      if (quote.cost < n && quote.cost <= clicks)
        return { cost: 0, clicks: quote.cost, used: quote.used, risk: quote.cost * 1.2, damage: 0, installRisk: unpriced }
    }
    const used = partial ? { [partial.uid]: 1 } : undefined
    if (clicks >= n) return { cost: 0, clicks: n, risk: n * 1.2, damage: 0, installRisk: unpriced, used }
    // We may still click through just the stops. Price the install
    // as unresolved instead of certifying the same board at access.
    const stops = iceClicks(ice, effects.filter(fx => subDanger(fx) >= 9).length)!
    if (clicks >= stops)
      return { cost: 0, clicks: stops, risk: stops * 1.2, damage: 0, ...installs(effects), used }
  }
  // Hunger can pay for the plain stops on mixed ice such as Enigma.
  // Other effects still fire. Adam can buy one break with two clicks.
  let used: Spend | undefined, paidClicks = 0
  const hunger = x.breakers.find(t => baseDesign(t.id!) === 'endless_hunger' && supports(t.id!, ice) &&
    strength(t) >= iceStrength(v, ice, s))
  const stops = effects.filter(fx => fx?.end === 'run').length
  if (hunger && stops && stops <= (pool.limits?.[hunger.uid] ?? 0)) {
    used = { [hunger.uid]: stops }
    effects = effects.filter(fx => fx?.end !== 'run')
  }
  const directive = !fracterOnly(ice) && v.rig.find(t => cardHints[t.id!]?.oncePerTurnBreakClicks &&
    clicks >= cardHints[t.id!]!.oncePerTurnBreakClicks! &&
    !t.suppressed && !t.facedown && !x.m.usedTools?.includes(t.uid) && !pool.usedCrew?.includes(t.uid))
  if (directive && effects.some(fx => subDanger(fx) >= 12 || fx?.installFrom && priority(fx) >= 9)) {
    effects = [...effects].sort((a, b) => priority(b) - priority(a)).slice(1)
    paidClicks = cardHints[directive.id!]!.oncePerTurnBreakClicks!
  }
  if (effects.some(fx => subDanger(fx) >= 12 && !(fx?.end === 'unless' && fx.damage))) {
    if (traced && !partial && !paidClicks && !used &&
        effects.at(-1)?.end === 'conditional')
      return tracePassage(v, s, ice, effects.length, clicks, bank, budget)
    return
  }
  let cost = 0
  const returns = effects.filter(fx => fx?.returnToGrip).length
  if (returns) {
    // The Corp chooses what leaves play. On a partial break, protect
    // the rig first, just as the live picker does.
    const fee = iceBreakFee(v, ice, returns)
    if (Number.isFinite(fee) && budget >= fee) {
      cost = fee
      effects = effects.filter(fx => !fx?.returnToGrip)
    } else if (v.rig.length) {
      // Don't promise an installed answer to a later stop if the Corp
      // can simply return it. The innermost ice can still be passed.
      for (let i = s.ice.findIndex(t => t.uid === ice.uid) - 1; i >= 0; i--) {
        const inner = s.ice[i]
        if (inner.rezzed && iceEffects(inner, s, v).some(fx => fx?.end || fx?.noSteal)) return
      }
    }
  }
  const damage = effects.reduce((n, fx) => n + (fx?.damagePerTag ? v.runner.tags ?? 0 : fx?.damage ?? 0), 0)
  const tags = effects.filter(fx => fx?.tag).length
  if (paidClicks && directive) (pool.usedCrew ??= []).push(directive.uid)
  return {
    cost, drain: creditLoss(effects), used: partial ? { ...used, [partial.uid]: 1 } : used,
    ...installs(effects),
    noSpend: effects.some(fx => fx?.noSpend),
    clicks: paidClicks,
    risk: 1.2 * paidClicks + 0.5 * effects.length + 1.1 * damage + (tags && !x.runnerStyle().tags ? 1.8 : 0),
    damage, tags,
    damageToll: effects.reduce((n, fx) => n + (fx?.end === 'unless' ? fx.damage ?? 0 : 0), 0),
  }
}
