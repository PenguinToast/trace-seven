import { breakPool, spend } from '../breakDiscounts.ts'
import { cards } from '../../catalog.ts'
import { cardHints, icePreview } from '../../registry.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { gripChance } from '../opponent.ts'
import { classes, encounterInstallCost, heapSwapCost, hostedBypassCost, iceEffects, iceFee, iceStrength, planBreak, removeIce } from '../encounters.ts'
import { counters, isAgenda, spec, threat } from '../shared.ts'

// The current legal quote includes modifiers such as Tread Lightly.
export function rezPrice(a: Action, f?: Face) {
  return a.creditCost ?? spec(f).cost ?? 0
}

export const trap = (p: Face) => !!spec(p)?.subtypes.includes('ambush')

function tagOnPass(x: Context, ice: Face) {
  return x.opponent?.list && x.m.corpStyle?.punish && cardHints[ice.id!]?.runTag === 'passWithoutDecoder'
}

// A basic clear costs two credits and a click. A non-decoder break
// still concedes the tag. Preserve paid tools when taking the tag is cheaper.
function passage(x: Context, ice: Face, s: Server, pool = breakPool(x), rezBudget = Infinity) {
  if (!tagOnPass(x, ice)) {
    const broken = planBreak(x, ice, s, '', pool, { rezBudget })
    const bypass = x.opponent?.list ? hostedBypassCost(ice, s) : Infinity
    return bypass < broken.cost ? { cost: bypass, used: {}, grip: 0 } : broken
  }
  const breakers = x.breakers.filter(f => spec(f).subtypes.includes('decoder'))
  const tools = pool.tools.filter(t => t.rule.kind === 'weaken')
  const clean = planBreak({ ...x, breakers }, ice, s, '', { ...pool, tools }, { rezBudget })
  return clean.cost <= 3 ? clean : { cost: 3, used: {}, grip: 0 }
}

// Judge the *passage*, not the printed rez cost. In particular, a tax
// that can be taken as damage is not a wall against a full grip.
export function iceThreat(x: Context, f: Face, s: Server, cost = passage(x, f, s).cost) {
  const r = x.v.runner
  const threat = Math.min(9, cost)
  if (tagOnPass(x, f)) return threat
  switch (f.id) {
    case 'tithe':
      return 0.6
    case 'diviner':
      return Math.min(threat, 1.9)
    case 'karuna':
      return Math.min(threat, r.hand.length >= 4 ? 3 : 5)
    case 'bran_1_0':
      return Math.min(threat, 4.5)
    case 'funhouse':
      return Math.min(threat + 1.3, 2.3)
    case 'whitespace':
      return r.credits >= 7 ? Math.min(threat, 2.6) : threat
    case 'n_pot': {
      // Even without a decoder the Runner can pay 3 per live subroutine.
      const level = Math.max(x.v.corp.points, r.points)
      return Math.min(threat, level >= 4 ? 9 : level >= 2 ? 6 : 3)
    }
    case 'ping':
      return threat + (!f.rezzed ? 0.6 : 0)
    case 'sandstone':
      return Math.max(1, threat - 0.75)
    case 'afshar':
      return s.id === 'hq' ? Math.max(3, threat) : threat
    case 'envelopment':
      return f.rezzed && !counters(f, 'power') ? 0 : threat
    default: {
      const effects = iceEffects(f, s)
      if (spec(f).subtypes.includes('bioroid')) return Math.min(threat, 3.5)
      if (effects.some(fx => fx?.end && fx.end !== 'unless')) return threat
      if (effects.some(fx => fx?.end === 'unless')) return Math.min(threat, 3.3)
      if (x.m.corpStyle?.punish && effects.some(fx => fx?.tag)) return Math.min(threat, 4.3)
      if (effects.some(fx => fx?.damage || fx?.damagePerTag)) return Math.min(threat, 3.1)
      if (effects.some(fx => fx?.trash)) return Math.min(threat, 2.7)
      return Math.min(threat, 0.9)
    }
  }
}
// One bypass or removal answers a single encounter. A counter spent
// earlier this turn refreshes for the Runner's next turn, not mid-run.
function canBypass(x: Context, ice: Face, s: Server) {
  return x.v.rig.some(f => {
    const rule = cardHints[f.id!]?.bypassIce
    if (!rule || f.suppressed) return false
    return threat(x.v) >= rule.removeAtThreat ||
      (counters(f, 'power') > 0 && iceStrength(x.v, ice, s) <= rule.powerLimit &&
       (x.v.active === 'corp' || !f.turnLimits?.[0]?.used))
  })
}

// Pay for the defenses in the order the Runner encounters them. A
// rezzed layer costs nothing. A facedown upgrade still needs a budget.
export function serverDefense(x: Context, s: Server, budget: number, bypass?: Face) {
  const pool = breakPool(x)
  let clickBreak: { clicks: number; tax: number; required: boolean } | undefined
  let tax = 0,
    toll = 0,
    paid = 0,
    stop = false,
    tagged = false
  for (let i = s.ice.length - 1; i >= 0; i--) {
    const ice = s.ice[i]
    const fee = ice.rezzed ? 0 : x.opponent?.list ? iceFee(x, ice, s) : (spec(ice).cost ?? 0)
    if (budget - paid < fee) continue
    if (x.opponent?.list && !ice.rezzed && cardHints[ice.id!]?.purgeOnRez)
      for (const tool of pool.tools) if (tool.rule.counter === 'virus') tool.uses = 0
    // A removal still costs the Corp the rez. Spend its counters only
    // once and leave the remaining layers and root defenses in place.
    if (ice === bypass) {
      const answer = canBypass(x, ice, s) ? { cost: 0, used: {} }
        : removeIce(x, ice, s, x.v.runner.credits + 3, pool)
      if (answer) {
        spend(pool, answer.used)
        tax += answer.cost
        paid += fee
        continue
      }
    }
    const { cost, used, grip } = passage(x, ice, s, pool, budget - paid - fee)
    const value = iceThreat(x, ice, s, cost)
    spend(pool, used, grip)
    // Even a free passage can consume a tool needed farther in.
    if (!value && !Object.keys(used).length) continue
    paid += fee
    const tag = cardHints[ice.id!]?.runTag
    if ((!ice.rezzed && tag === 'rez') ||
        (tag === 'passWithoutDecoder' && !x.breakers.some(f => spec(f).subtypes.includes('decoder'))) ||
        (!Number.isFinite(cost) && iceEffects(ice, s).some(fx => fx?.tag))) tagged = true
    tax += value
    // Keep the usual deterrence score, but let a full-turn forecast
    // budget clicks for the subs that would prevent a winning steal.
    const batch = icePreview[ice.id!]?.clicks
    if (batch && value && x.opponent?.list) {
      const stops = iceEffects(ice, s).filter(e => e?.end || e?.noSteal).length
      clickBreak ??= { clicks: 0, tax: 0, required: false }
      clickBreak.clicks += batch * Math.ceil(stops / batch)
      clickBreak.tax += value
      clickBreak.required ||= !!stops && !Number.isFinite(cost)
    }
    // Damage, tags and the option to click through a bioroid can all
    // deter a run without taking credits out of the Runner's next turn.
    if (Number.isFinite(cost) && !spec(ice).subtypes.includes('bioroid') &&
        iceEffects(ice, s).some(fx => fx?.end === 'run')) toll += Math.min(cost, value)
    if (ice.id !== 'n_pot' && value >= 7 && !Number.isFinite(cost)) stop = true
  }
  const gate = s.root.find(f => !f.suppressed && cardHints[f.id!]?.approachToll)
  const fee = gate && !gate.rezzed ? spec(gate).cost ?? 0 : 0
  const rule = gate && budget - paid >= fee ? cardHints[gate.id!]?.approachToll : undefined
  const choice = rule && { ...rule, tax: Math.min(rule.credits, rule.clicks * 1.5) }
  if (choice) {
    paid += fee
    tax += choice.tax
  }
  for (const t of s.root) {
    const fee = t.rezzed ? 0 : (spec(t).cost ?? 0)
    if (budget - paid < fee) continue
    if (t.id === 'anoetic_void') {
      // Every stop buys another trip through the ice and costs the Runner
      // a click. They can still get through once credits or HQ run out.
      const cards = x.v.corp.hand.filter((card) => !isAgenda(card)).length
      const uses = Math.floor(Math.min(cards, budget - paid - fee) / 2)
      if (uses) {
        tax += (tax + 3) * uses
        paid += fee + 2 * uses
      }
    }
    if (t.id === 'reduced_service') {
      const toll = t.rezzed ? counters(t, 'power') : Math.min(4, budget - paid)
      tax += 2 * toll
      if (!t.rezzed) paid += toll
    }
    if (t.id === 'border_control' || t.id === 'daniela_jorge_inacio') {
      paid += fee
      tax += 2
    }
  }
  // A tag can buy a second run through the ice. Reserve the asset's
  // rez cost, and count the option only once, outside its own server.
  if (x.opponent?.list && tagged && !stop) {
    const source = x.roots.find(f => cardHints[f.id!]?.spendTagToStopOtherServer && !s.root.includes(f) &&
      (f.rezzed || budget - paid >= (spec(f).cost ?? 0)))
    if (source) {
      if (!source.rezzed) paid += spec(source).cost ?? 0
      tax += 2.5
    }
  }
  return { tax, toll, paid, stop, ...(choice && { choice }), ...(clickBreak && { clickBreak }) }
}
export const protection = (x: Context, s: Server, budget: number) => serverDefense(x, s, budget).tax

// A fresh installation can change which layer deserves a limited break.
// Compare complete routes with the same bank before committing this click.
export function addedDefense(x: Context, s: Server, ice: Face, budget: number) {
  const alone = iceThreat(x, ice, s)
  if (!x.hard || !x.strategy.shared || alone || !s.ice.length ||
      budget < s.ice.length + (spec(ice).cost ?? 0) || !breakPool(x).tools.some(t => !t.target)) return alone
  if (protection(x, s, budget)) return alone
  const after = { ...s, ice: [...s.ice, ice] }
  return protection(x, after, budget - s.ice.length)
}

// For an agenda left out through the Runner's turn, price a single
// mid-run install across the whole route. One search cannot fetch two
// different breakers, and a trashed program no longer helps on the run.
export function scoringDefense(x: Context, s: Server, budget: number) {
  let guard = serverDefense(x, s, budget)
  const { rig, runner } = x.v
  if (!x.hard || !x.strategy.shared || !guard.tax) return guard
  const lone = x.opponent?.list && s.ice.length === 1 && !s.root.some(t => spec(t).type === 'upgrade')
  if (x.opponent?.list) for (const ice of s.ice) {
    if (!canBypass(x, ice, s) && !removeIce(x, ice, s, runner.credits + 3)) continue
    const alt = serverDefense(x, s, budget, ice)
    if (!alt.stop && (guard.stop || alt.tax < guard.tax)) guard = alt
  }
  const free = (runner.maxMemory ?? 4) - (runner.memory ?? 0)
  function consider(id: string, setup: number, source?: Face, sacrifice?: Face) {
    if ((cards[id].memory ?? 0) > free + (spec(sacrifice)?.memory ?? 0)) return
    // A program hosted on the encountered ice need not be a conventional breaker.
    if (lone && !classes[id]) {
      const cost = encounterInstallCost(x, id, s.ice[0], s, setup)
      if (Number.isFinite(cost) && (guard.stop || cost < guard.tax)) guard = { ...guard, stop: false, tax: cost, toll: 0 }
      return
    }
    const breaker = { id, uid: source?.uid ?? '' }
    const next = {
      ...x,
      v: { ...x.v, rig: rig.filter(t => t !== sacrifice && t !== source).concat(breaker) },
      breakers: [...x.breakers, breaker],
    }
    const alt = serverDefense(next, s, budget)
    if (!alt.stop && (guard.stop || alt.tax + setup < guard.tax)) guard = { ...alt, tax: alt.tax + setup }
  }
  const usable = (id: string) => classes[id] || (lone && cardHints[id]?.discount?.target === 'host')
  if (x.v.active === 'corp') for (const id of x.opponent?.held ?? []) {
    const cost = cards[id].cost ?? 0
    if (usable(id) && cost <= runner.credits + 2) consider(id, cost + 1)
  }
  const chip = rig.find(t => cardHints[t.id!]?.heapSwapDiscount !== undefined && !t.suppressed)
  if (chip) {
    const spare = rig.find(t => spec(t)?.type === 'program' && !classes[t.id!] && !t.hosted?.length)
    if (spare) for (const f of runner.discard) {
      if (!f.id || !usable(f.id)) continue
      consider(f.id, heapSwapCost(chip.id!, f), chip, spare)
    }
  }
  const search = rig.find(t => cardHints[t.id!]?.stackSearchCost !== undefined && !t.suppressed)
  if (search && runner.deck && x.opponent?.list) {
    // A missing copy might be in the grip instead. The Runner could also
    // install it before running. Cost the search without peeking at either pile.
    const fee = cardHints[search.id!]!.stackSearchCost!
    for (const id in x.opponent.list) {
      if (!usable(id) || !x.opponent.possible(id)) continue
      const setup = fee + (cards[id].cost ?? 0)
      if (setup <= runner.credits + 3) consider(id, setup, search, search)
    }
  }
  return guard
}

// Estimate the chance of a matching install from an unknown grip.
// One click to install and one to run leave at most two basic credits.
export function gripAnswerRisk(x: Context, ice: Face, s: Server) {
  const { runner } = x.v
  if (!runner.hand.length || !x.opponent?.list) return 0
  let copies = 0
  for (const id in x.opponent.list) {
    if (!classes[id] && cardHints[id]?.discount?.target !== 'host') continue
    if (encounterInstallCost(x, id, ice, s) <= runner.credits + 2) {
      if (x.opponent.held?.includes(id)) return 1
      copies += x.opponent.possible(id)
    }
  }
  return gripChance(runner, copies)
}

// A large bank cannot pay a click-only steal cost. Count just the
// unconditional end-the-run subs, in batches, on funded layers that
// the installed rig cannot break. A once-per-turn stop buys a retry,
// but the sacrificed layer no longer charges anything on that run.
export function blocksByClicks(x: Context, s: Server, agenda: Face, budget: number) {
  const { corp, runner, rig } = x.v
  if (!x.opponent?.list || !s.ice.some(f => icePreview[f.id!]?.clicks)) return false
  const sacrifice = !corp.identity.suppressed && cardHints[corp.identity.id!]?.trashToStop
  const steal = cardHints[agenda.id!]?.stealCost?.clicks ?? 0
  let available = 4, extra = 0, hardest = 0
  let retry = !!sacrifice && s.root.some(f =>
    f.rezzed && spec(f).type === 'upgrade' && spec(f).subtypes.includes(sacrifice))
  for (const f of rig) {
    if (f.suppressed || f.facedown) continue
    const hint = cardHints[f.id!]
    if (hint?.stackSearchCost !== undefined || hint?.heapSwapDiscount !== undefined) return false
    available += hint?.extraClicks?.clicks ?? Number(f.id === 'swift')
  }
  for (let i = s.ice.length - 1; i >= 0; i--) {
    const f = s.ice[i], fee = f.rezzed ? 0 : iceFee(x, f, s)
    if (f.suppressed || fee > budget) continue
    budget -= fee
    const batch = icePreview[f.id!]?.clicks
    if (!batch || canBypass(x, f, s) || hostedBypassCost(f, s) <= runner.credits + available - 1 ||
        removeIce(x, f, s, runner.credits + available - 1)) continue
    const ends = iceEffects(f, s).filter(e => e?.end === 'run').length
    if (!ends || Number.isFinite(planBreak(x, f, s).cost) || gripAnswerRisk(x, f, s) >= 0.5) continue
    const clicks = batch * Math.ceil(ends / batch)
    extra += clicks
    if (sacrifice && spec(f).subtypes.includes(sacrifice)) {
      retry = true
      hardest = Math.max(hardest, clicks)
    }
  }
  return 1 + extra + steal + (retry ? 1 + extra - hardest : 0) > available
}
