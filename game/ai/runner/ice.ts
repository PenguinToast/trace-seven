import { cards } from '../../catalog.ts'
import { advanceable, breakerRates, cardHints, icePreview } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { breakCost, classes, encounterFee, firstEncounter, iceClicks, iceEffects, iceFee, iceStrength, openIce, planBreak, supports } from '../encounters.ts'
import { counters, iceBlank, spec, threat } from '../shared.ts'

// Bypassing during the encounter still passes the ice without a break.
export const decoderPassTag = (ice: Face) => cardHints[ice.id!]?.runTag === 'passWithoutDecoder' && !iceBlank(ice)
export const fundedDecoder = (x: Context, ice: Face, s: Server, via: string, budget: number) =>
  x.breakers.some(t => spec(t).subtypes.includes('decoder') && breakCost(x, t, ice, s, via) <= budget)

function canBypass(x: Context, tool: Face, ice: Face, s: Server) {
  const rule = cardHints[tool.id!]?.bypassIce
  return !!rule && !tool.suppressed && !tool.facedown &&
    (threat(x.v) >= rule.removeAtThreat || (counters(tool, 'power') > 0 &&
      !tool.turnLimits?.[0]?.used && iceStrength(x.v, ice, s) <= rule.powerLimit))
}

export function opensRoute(x: Context, ice: Face, s: Server) {
  if (!x.opponent?.list || !x.v.rig.some(t => canBypass(x, t, ice, s))) return false
  // Bypassing a bioroid leaves it rezzed. LEO can still sacrifice it.
  const id = x.v.corp.identity
  const stop = !id.suppressed && !id.turnLimits?.[0]?.used && cardHints[id.id!]?.trashToStop
  return !stop || ![...s.root, ...s.ice].some(f => f.rezzed && spec(f)?.subtypes.includes(stop))
}

export function saveBypass(x: Context, tool: Face) {
  const { run, runner } = x.v
  const ice = x.face(run?.ice), s = x.server(run?.server)
  const bank = runner.credits + (run?.credits ?? 0)
  if (!ice || !s || planBreak(x, ice, s, x.m.runCard).cost > bank) return false
  return s.ice.slice(0, s.ice.indexOf(ice)).some(t =>
    t.rezzed && canBypass(x, tool, t, s) &&
    planBreak(x, t, s, x.m.runCard).cost > bank && !openIce(x, t, s, runner.clicks, bank))
}

// Estimate how often a facedown layer could be rezzed against a gap in
// this rig. With a candidate breaker, count only gaps it would cover.
// Actual installations need not be a random sample of the remaining ice.
export function uncoveredIceShare(x: Context, rezBudget: number, breaker?: string, site?: Server, layer?: Face, first = false) {
  const opponent = x.opponent
  if (!opponent?.list) return
  let total = 0, uncovered = 0
  for (const id in opponent.list) {
    const card = cards[id]
    if (card.type !== 'ice') continue
    const copies = opponent.possible(id)
    if (!copies) continue
    total += copies
    if ((card.cost ?? 0) > rezBudget) continue
    const possible = { uid: layer?.uid ?? '', id, hosted: layer?.hosted, counters: layer?.counters }
    const ice = first ? firstEncounter(x, possible) : possible
    if (breaker && !supports(breaker, ice)) continue
    // An installed AI or fixed-strength breaker often leaves gaps
    // even among matching subtypes. Include this layer's public host
    // and server while the identity itself remains hypothetical.
    if (!x.breakers.some(b => {
      if (!supports(b.id!, ice)) return false
      const rates = breakerRates[b.id!]
      return !!(rates?.boost && rates.batch && !rates.target && b.id !== 'eater') ||
        Number.isFinite(breakCost(x, b, ice, site))
    })) uncovered += copies
  }
  return total ? uncovered / total : 0
}

const coreIce = Object.entries(icePreview).flatMap(([id, ice]) => {
  const damage = ice?.subs.reduce((sum, sub) => sum + (sub.core ? sub.damage ?? 0 : 0), 0)
  return damage ? [{ id, uid: '', damage }] : []
})

// A breaker in grip or on the table is only an answer when the Runner
// can also fund its break. Wait if the permanent loss would be lethal
// on the next score and installing or banking first can avoid it.
export function risksHandLimit(x: Context, site: Server, room: number, rez: number, bank: number) {
  return !!x.opponent?.list && coreIce.some(ice => {
    if (ice.damage <= room || !x.opponent!.possible(ice.id) || iceFee(x, ice, site) > rez) return false
    const quote = planBreak(x, ice, site)
    if (quote.cost <= bank) return false
    return Number.isFinite(quote.cost) || x.v.runner.hand.some(f => classes[f.id!] && supports(f.id!, ice))
  })
}

// Advancement is evidence, not an identification. A funded,
// advanceable destroyer is dangerous even if most listed ice is covered.
export function risksPrograms(x: Context, site: Server, layer: Face, rez: number, bank: number, first = false) {
  if (!x.opponent?.list || !x.breakers.length || !layer.counters?.advancement) return false
  for (const id in x.opponent.list) {
    if (!advanceable.has(id) || !icePreview[id]?.subs.some(fx => fx.trash) || !x.opponent.possible(id)) continue
    const possible = { ...layer, id }
    const ice = first ? firstEncounter(x, possible) : possible
    if (iceFee(x, ice, site) <= rez && planBreak(x, ice, site).cost > bank) return true
  }
  return false
}

// The opponent counts already exclude faceup cards on the board. A
// remembered print in either central pile can't occupy an unknown slot.
export function icePool(x: Context) {
  const o = x.opponent!
  const unseen = new Map<string, number>()
  for (const id in o.list) {
    if (cards[id].type === 'ice' && o.possible(id)) unseen.set(id, o.possible(id))
  }
  const located = [...o.held ?? [], ...x.rd ?? [], ...x.turnSetup?.displacedHQ ?? []]
  for (const site of x.v.servers)
    for (const f of site.ice) if (!f.id && f.seenId) located.push(f.seenId)
  for (const id of located) {
    const n = id && unseen.get(id)
    if (n && n > 1) unseen.set(id!, n - 1)
    else if (id) unseen.delete(id)
  }
  return unseen
}

// Restrict the cash comparison to unconditional stops with ordinary
// credit rez costs. A bioroid click, an affordable tutor or a bypass
// can make an apparently contested layer passable already.
export function rezScenarios(x: Context, site: Server, layer: Face, pool: Map<string, number>, via = '',
  bank = x.v.runner.credits) {
  const { v } = x
  const known = layer.id ?? layer.seenId
  const prints = known ? [[known, 1] as const] : [...pool]
  return prints.map(([id, n]) => {
    const f = { ...layer, id }, ice = layer === site.ice.at(-1) ? firstEncounter(x, f) : f
    const rows = iceEffects(ice, site, v), hint = cardHints[id]
    const fee = iceFee(x, f, site)
    const closed = fee <= v.corp.credits && !hint?.derezToRez && !hint?.forfeitToRez &&
      rows.some(row => row?.end === 'run') && !iceClicks(ice) && !opensRoute(x, ice, site) &&
      planBreak(x, ice, site, via).cost > bank && !openIce(x, ice, site, v.runner.clicks - 1, bank)
    const plain = closed && !hint?.runTag && !hint?.advancedEncounterDamage && !encounterFee(ice) &&
      rows.every(row => row?.end === 'run' && !row.damage && !row.tag && !row.credit && !row.trash && !row.creditLoss)
    return { id, n, fee, later: iceFee(x, f, site, false), closed, plain, hidden: !known }
  })
}

// The Corp can choose to let the run through, but a costly one-shot
// reward is a poor bet against many affordable hard stops.
export function eventStopRisk(x: Context, site: Server, via: string, bank: number) {
  const layer = site.ice.at(-1), hint = cardHints[via]
  if (!x.opponent?.list || !layer || layer.rezzed || layer.seenId ||
      x.m.blockOuter || hint?.maxIceRezzes === 0 || hint?.bypassDuringRun || hint?.increaseRunRez || hint?.iceRezModifier) return 0
  let stops = 0, total = 0
  for (const row of rezScenarios(x, site, layer, icePool(x), via, bank)) {
    total += row.n
    if (row.closed) stops += row.n
  }
  return total ? stops / total : 0
}
