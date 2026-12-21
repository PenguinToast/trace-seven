import { subtypeValue } from './declarations.ts'
import { currentIntent } from '../intent.ts'
import { clickIncome } from '../runEconomy.ts'
import { clickRoute, run } from './runs.ts'
import { advanceable, breakerRates, cardHints, icePreview } from '../../registry.ts'
import { baseDesign } from '../../reboot.ts'
import { breakPool } from '../breakDiscounts.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { disposableBypass, heapBreakers } from '../specialBreakers.ts'
import { programPrice } from './programs.ts'
import { arissanaCost, breakPriority, bypassBlocked, encounterFee, iceStrength, inwardSwap, iceEffects, iceTypes, removeIce, breakCost, breaksNeeded, classes, encounterInstallCost, hostedBreakerCost, lethalSubs, livePotSubs, planBreak, price, remaining, rowEffect, simulchipCost, supports } from '../encounters.ts'
import { encounterBudget, facingBangun } from './targets.ts'
import { escapeRun } from './escape.ts'
import { counters, has, isAgenda, plan, type Plan, remote, skip, spec, strength } from '../shared.ts'

const protection = 'Stop the dangerous subroutines using the available counters or credits.'
const pumpReason = 'Reach the strength required to use this breaker.'

// Breaker declarations and X-cost menus carry stable handles and modes.
// The newly installed copy must not count as an alternative to itself.
export function breakerChoice(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, focus = v.focus
  if (!focus?.id || !classes[focus.id]) return
  const id = baseDesign(focus.id)
  const rule = breakerRates[focus.id]?.target, h = cardHints[focus.id]
  const chooseSite = rule === 'chosenServer', types = h?.declaredIceTypes
  let mode = a.mode ?? a.server
  // Legacy declaration menus had no explicit modes. Infer a slot
  // only for a complete ordered menu, never a subset of targets.
  if (mode === undefined && a.kind === 'choice' && (types || chooseSite)) {
    const menu = v.actions.filter(t => t.kind === 'choice')
    const ids = types ?? v.servers.map(s => s.id)
    if (menu.length === ids.length && menu.every(t => t.mode === undefined && !t.server))
      mode = ids[menu.indexOf(a)]
  }
  const b = x.face(focus.uid) ?? focus
  const ice = x.face(v.run?.ice), s = x.server(v.run?.server)
  const others = { ...x, breakers: x.breakers.filter(t => t.uid !== b.uid) }
  if (ice && s && a.answer !== undefined) {
    let use: boolean | undefined
    if (heapBreakers.has(id))
      use = !has(x.breakers, id) && encounterInstallCost(x, id, ice, s, programPrice(v, id)) <= encounterBudget(v) &&
        price(x, ice, s) > breakCost(x, { uid: '', id }, ice, s)
    if (h?.markedBypass)
      use = (ice.subs?.length ?? 0) <= price(x, ice, s, x.m.runCard) + encounterFee(ice)
    if (id === 'engolo' || id === 'laamb') {
      const cost = breakCost(x, b, ice, s)
      use = !iceTypes(ice).includes(classes[id]) && cost <= encounterBudget(v) && cost < price(others, ice, s)
    }
    if (use !== undefined) return plan(a.answer === use ? 10 : 0, protection)
  }
  if (ice && (id === 'paperclip' || id === 'fawkes') && typeof mode === 'number') {
    const amount = id === 'paperclip' ? breakCost(x, b, ice, s) : strength(ice) - strength(b)
    return plan(-Math.abs((a.amountOffer?.pay ?? mode) - amount), pumpReason)
  }
  if (id === 'crypsis' && mode === 'virus') return plan(10, protection)
  if (id === 'mammon' && typeof mode === 'number') {
    const need = v.servers.reduce((most, site) => Math.max(most, site.ice.reduce((n, t) =>
      n + (!t.id ? 1 : price(others, t, site) > 2 ? breaksNeeded(t, site, v) : 0), 0)), 0)
    return plan(-Math.abs(mode - Math.min(need, Math.ceil(v.runner.credits / 2))), protection)
  }
  const target = currentIntent(x)?.server
  if (f && (h?.markedBypass || rule === 'host')) {
    const site = v.servers.find(t => t.ice.some(q => q.uid === f.uid))
    if (!site) return
    if (h?.markedBypass && bypassBlocked(f, site)) return skip
    const gain = f.id ? Math.min(12, price(others, f, site)) -
      (h?.markedBypass ? iceEffects(f, site, v).length : breakCost(x, { id: focus.id, uid: '' }, f, site)) : 2
    return plan((f.uid === ice?.uid ? 25 : site.id === target && gain > 0 ? 14 : site.id === 'rd' ? 1 : 0) + Math.max(-10, gain), protection)
  }
  if (!(rule === 'equal' && typeof mode === 'number' ||
      (chooseSite || types) && typeof mode === 'string')) return
  if (types && target && typeof mode === 'string' && types.includes(mode)) {
    const site = x.server(target)
    if (site) return plan(subtypeValue(x, b, site, mode), protection)
  }
  if (chooseSite && target && mode === target && x.server(target)) return plan(100, protection)
  let score = mode === 'rd' ? 0.5 : 0
  if (typeof mode === 'number') score -= mode * 0.1
  for (const site of v.servers) {
    if (chooseSite && mode !== site.id) continue
    for (const layer of site.ice) {
      if (!layer.id || !supports(focus.id, layer)) continue
      const required = iceStrength(v, layer, site)
      if (rule === 'equal' && required !== strength(b) + Number(mode)) continue
      if (types && (!iceTypes(layer).includes(String(mode)) || required > strength(b))) continue
      score += (layer.uid === ice?.uid ? 20 : 0) + (site.id === target ? 3 : 1) * Math.min(6, price(others, layer, site))
    }
  }
  return plan(score, protection)
}

function partialBreak(a: Action, breaker: Face, ice: Face) {
  return a.breakCount !== undefined || (a.dynamic === 'pump' && strength(breaker) < strength(ice))
}

function endsRun(s: NonNullable<Face['subs']>[number]) {
  return !s.broken && !s.fired && !!s.subEffect?.end
}

// Brân can install ice from HQ or Archives. Pay to prevent that when
// possible, without spending the credits reserved for the ice inside it.
function coverBranInstall(x: Context, ice: Face, cost: number) {
  const s = x.server(x.v.run?.server)!
  if (!iceEffects(ice, s, x.v).some(fx => fx?.installFrom && breakPriority(x, s, fx) >= 9)) return false
  let spare = encounterBudget(x.v) - cost
  for (const inner of s?.ice ?? []) {
    if (inner.uid === ice.uid) break
    if (inner.rezzed) spare -= price(x, inner, s, x.m.runCard)
  }
  return spare >= 0
}

export function duringRun(x: Context, a: Action, f?: Face): Plan {
  const { v, hard } = x
  const r = v.runner, hand = r.hand.length, id = f?.id ?? ''
  if (!v.run) return skip
  if (a.kind === 'jack-out' && (hard || facingBangun(v))) {
    const s = x.server(v.run.server)
    const ahead = v.run.traversal?.iceAhead ?? Math.max(0, v.run.position - 1)
    const escape = s && escapeRun(x, s, hand, ahead)
    if (escape) return escape
    if (hard && v.heist?.job === 'hq' && v.heist.systems?.probe?.live && s && !remote(s) &&
        !x.m.runCard && r.credits < 4 && r.clicks && r.points < 5)
      return plan(15, 'Jack out to collect Ghost Probe and fund a second attack.')
  }
  const blocker = x.face(v.run.ice)
  if (blocker && f && v.phase === 'encounter-ice') {
    const site = x.server(v.run.server)!
    if (hard && classes[id] && partialBreak(a, f, blocker) && lethalSubs(blocker, site, v)) {
      const bank = encounterBudget(v)
      const cost = breakCost(x, f, blocker, site, x.m.runCard, 1)
      if (cost <= bank && price(x, blocker, site, x.m.runCard) > bank)
        return plan(12 - 0.15 * cost, protection)
    }
    // Unknown rows and self-trash paired with a penalty are still
    // threats. Only the complete, explicitly harmless rows may fire.
    const live = remaining(blocker)
    const safe = blocker.subs?.reduce((n, row, i) =>
      !row.broken && !row.fired && rowEffect(blocker, i, v)?.safeToFire ? n + 1 : n, 0)
    if (safe) {
      const auto = a.dynamic === 'auto-pump-and-break'
      if (live?.length === safe && (auto || partialBreak(a, f, blocker))) return skip
      if (auto && v.actions.some(t => t.card === f.uid && t.dynamic !== 'auto-pump-and-break' &&
          partialBreak(t, f, blocker))) return skip
      if (!auto && classes[id] && partialBreak(a, f, blocker)) {
        const cost = breakCost(x, f, blocker, site, x.m.runCard)
        if (cost <= encounterBudget(v)) return plan(12 - 0.15 * cost, protection)
      }
    }
    if (a.kind === 'runner-ability' && a.breakCount && !a.creditCost && blocker.uid === f.uid) {
      const cash = r.credits + (v.run.credits ?? 0)
      const fee = price(x, blocker, site, x.m.runCard) - Math.max(0, encounterBudget(v) - cash)
      if (clickRoute(x, site, blocker, x.m.runCard ?? '', r.clicks, cash, fee))
        return plan(16, 'Spend a click to break this bioroid’s “End the run” subroutine.')
    }
    if (cardHints[id]?.swapEncounter) {
      const inner = site.ice[site.ice.findIndex(t => t.uid === blocker.uid) - 1]
      return !live?.length && inwardSwap(x, blocker, inner, site, x.m.runCard) !== undefined
        ? plan(18, protection) : skip
    }
    // Crescentus only appears after a full break. Make them pay again
    // without giving them another beneficial effect on rez.
    if (cardHints[id]?.derezBrokenIce && a.kind === 'ability' && !icePreview[blocker.id!]?.onRez &&
        ((spec(blocker)?.cost ?? 0) >= 3 || has(v.rig, 'tech_trader')))
      return plan(12, 'Derez')
    if (cardHints[id]?.discount?.kind === 'weaken' && blocker.hosted?.some(t => cardHints[t.id!]?.virus?.weakensIce) &&
        removeIce(x, blocker, site, 0)?.used[f.uid]) return plan(25, 'Lower the ice’s strength to remove it or activate a breaker.')
    if (live?.length) {
      if (a.exceptSub !== undefined && cardHints[id]?.discount?.afterBreak) {
        const kept = blocker.subs![a.exceptSub]
        return plan(kept.broken ? 20 : 4 - breakPriority(x, site, rowEffect(blocker, a.exceptSub, v)), protection)
      }
      if (hard && cardHints[id]?.powerBreakTypes && counters(f, 'power') &&
          (a.dynamic === 'pump' && strength(f) < strength(blocker) || a.breakCount && a.creditCost === undefined) &&
          planBreak(x, blocker, site, x.m.runCard).used[f.uid])
        return plan(18, protection)
      if (id === 'eater' && !Number.isFinite(breakCost(x, f, blocker, site, x.m.runCard))) {
        // Preserve access if another breaker can answer this ice.
        if (price(x, blocker, site) <= encounterBudget(v)) return skip
      }
      if (baseDesign(id) === 'faust' && a.breakCount && v.actions.some(t => t.dynamic === 'auto-pump-and-break' &&
          t.id !== 'eater' && (t.creditCost ?? 0) <= 2)) return skip
      if (!a.dynamic && a.breakCount === undefined && a.kind === 'ability') {
        if (cardHints[id]?.infectToBreak) {
          const cost = breakCost(x, f, blocker, site)
          if (counters(blocker, 'virus') || cost > encounterBudget(v)) return skip
          return plan(cost <= price(x, blocker, site) ? 15 : 5, protection)
        }
        if (baseDesign(id) === 'wyrm' && a.pickVerb === 'Weaken' && strength(blocker) > 0 &&
            breakCost(x, f, blocker, site) <= encounterBudget(v)) return plan(7, protection)
        if ((baseDesign(id) === 'study_guide' || cardHints[id]?.virus?.sharedBreak) && strength(f) < strength(blocker) &&
            breakCost(x, f, blocker, site) <= encounterBudget(v)) return plan(7, pumpReason)
        if (id === 'ika' && !blocker.hosted?.some(t => t.uid === f.uid) &&
            breakCost(x, f, blocker, site) <= encounterBudget(v)) return plan(7, protection)
        if (id === 'flashbang') return plan(9, protection)
        if (disposableBypass.has(id) && price(x, blocker, site) > encounterBudget(v)) return plan(8, protection)
      }
    }
  }
  if (hard && blocker && f) {
    const site = x.server(v.run.server)
    const rule = cardHints[id]?.discount
    // Spend only tools reserved for this layer. If a discount requires
    // a prior break, make a single paid break before the automatic full one.
    if (site && (rule || v.rig.some(t => cardHints[t.id!]?.discount?.afterBreak))) {
      const pool = breakPool(x)
      const credits = encounterBudget(v)
      const quote = planBreak(x, blocker, site, x.m.runCard, pool, { credits })
      if (rule && quote.cost <= credits) {
        // Revolver's first and last shots have the same credit price. A
        // break tied to this ice can save those shots for another server.
        if (x.opponent?.list && rule.target && rule.kind === 'break' && !quote.used[f.uid] &&
            x.breakers.some(b => b.id === 'revolver' && supports(b.id, blocker))) {
          const other = { ...x, breakers: x.breakers.filter(b => b.id !== 'revolver') }
          const alternative = planBreak(other, blocker, site, x.m.runCard, pool, { credits })
          if (alternative.cost > quote.cost || alternative.used[f.uid])
            return plan(20, 'Stop the dangerous subroutines using the available counters or credits.')
        }
        if (rule.gripPump && a.dynamic === 'pump') {
          if (!quote.used[f.uid] || strength(f) >= strength(blocker)) return skip
          return plan(18, 'Reach the strength required to use this breaker.')
        }
        if (quote.used[f.uid]) return rule.kind === 'weaken'
          ? plan(21, 'Lower the ice’s strength first to save credits on the break.')
          : plan(20, 'Stop the dangerous subroutines using the available counters or credits.')
        if (rule.kind === 'break' || !has(v.rig, 'arruaceiras_crew')) return skip
      }
      if (!blocker.subs?.some(t => t.broken) && pool.tools.some(t => t.rule.afterBreak && quote.used[t.uid])) {
        if (a.dynamic === 'auto-pump-and-break') return skip
        if (partialBreak(a, f, blocker) && (classes[id] || a.kind === 'runner-ability'))
          return plan(18 - (a.creditCost ?? 0) * 0.1, 'Stop the dangerous subroutines using the available counters or credits.')
      }
    }
  }
  if (blocker?.id === 'n_pot' && v.phase === 'encounter-ice') {
    const live = livePotSubs(v, blocker)
    if (!live) return a.kind === 'continue'
      ? plan(30, 'The remaining N-Pot subroutines cannot end the run at this threat level.') : skip
    if (a.kind === 'runner-ability' && id === 'n_pot' && price(x, blocker) === 3 * live)
      return plan(16, 'Use N-Pot’s own break ability for the active subroutines.')
    if (f && supports(id, blocker) && a.breakCount && a.dynamic !== 'auto-pump-and-break' &&
        live < (remaining(blocker)?.length ?? 0))
      return plan(15, 'Break the active subroutines. Save credits on the inactive ones.')
    if (a.dynamic === 'auto-pump-and-break' && (a.creditCost ?? 0) > price(x, blocker)) return skip
  }
  if (!blocker || !f) return skip
  if (blocker.id === 'bran_1_0' && blocker.subs?.length === 3 &&
      rowEffect(blocker, 0, v)?.installFrom && blocker.subs[1].broken && blocker.subs[2].broken &&
      (a.dynamic === 'auto-pump-and-break' || partialBreak(a, f, blocker))) {
    const cost = a.dynamic === 'pump' ? breakCost(x, f, blocker, x.server(v.run.server), x.m.runCard) : a.creditCost
    if (cost && !coverBranInstall(x, blocker, cost)) return skip
  }
  // When Syailendra can only advance ice, spending several credits
  // just to prevent one counter may cost us the breach or the next run.
  if (x.opponent?.list && blocker.id === 'syailendra' && blocker.subs?.length === 3 &&
      !blocker.subs[0].subEffect && blocker.subs[1].broken && blocker.subs[2].broken &&
      (a.dynamic === 'auto-pump-and-break' || partialBreak(a, f, blocker)) &&
      (a.dynamic === 'pump' ? breakCost(x, f, blocker, x.server(v.run.server), x.m.runCard) : a.creditCost ?? 0) >= 3 &&
      !v.servers.some(s => s.root.some(t => !t.id || isAgenda(t) || advanceable.has(t.id)))) return skip
  if (a.dynamic === 'auto-pump-and-break') {
    // Break ties in favor of a repeatable answer. A single credit saved
    // still takes priority when the next layer or steal needs that credit.
    const limited = x.opponent?.list && (a.counterBoost?.count || a.breakCounter?.count)
    return plan(
      14 - 0.3 * (a.creditCost ?? 4) - 0.2 * (cardHints[id]?.successfulBreakLoss ?? 0) -
        (id === 'mayfly' ? 2 : 0) - (limited ? 0.01 : 0),
      'Break the remaining subroutines before they fire.',
    )
  }
  if (a.kind === 'runner-ability' && id === 'bran_1_0') {
    const need = blocker.subs?.filter(endsRun).length ?? 0
    if (!need && hard && coverBranInstall(x, blocker, 0)) return plan(6, protection)
    if (!need || r.clicks < need) return skip
    const cost = price(x, blocker, x.server(v.run.server), x.m.runCard)
    const save = !x.easy && cost > 5 && !coverBranInstall(x, blocker, cost)
    return plan(save ? 14 : 6, 'Spend a click to break this bioroid’s “End the run” subroutine.')
  }
  if (!hard && cardHints[id]?.discount?.kind === 'weaken' &&
      x.breakers.some((b) => supports(b.id!, blocker) && strength(b) < strength(blocker)))
    return plan(21, 'Lower the ice’s strength first to save credits on the break.')
  return encounterValue(x, a, f, blocker) ?? skip
}

function encounterValue(x: Context, a: Action, b: Face, ice: Face): Plan | undefined {
  const { v } = x
  if (v.phase !== 'encounter-ice') return
  const unbroken = remaining(ice)
  if (!unbroken?.length) return
  const id = b.id || '',
    s = x.server(v.run?.server)
  const lower = 'Lower the ice’s strength to remove it or activate a breaker.'
  if (id === 'arruaceiras_crew' && a.abilityMode === 'trash') return plan(24, lower)
  if (id === 'arruaceiras_crew') {
    const reduction = breakPool(x).tools.reduce((n, t) =>
      n + (t.rule.kind === 'weaken' && !t.rule.onEncounter ? t.uses * t.rule.amount : 0), 0)
    if (strength(ice) <= 2 + reduction) return plan(19, lower)
    // Taking a tag would switch off the ice's own break ability.
    if (ice.id === 'f2p' && !v.runner.tags && v.actions.some(t => t.kind === 'runner-ability')) return skip
    if (x.runnerStyle().tags) return plan(19, lower)
  }
  if (cardHints[id]?.discount?.kind === 'weaken' && has(v.rig, 'arruaceiras_crew') && strength(ice) > 0)
    return plan(20, lower)
  if (id === 'banner') return plan(8, protection)
  if (a.abilityMode === 'install' && cardHints[id]?.batchPrograms) {
    const budget = encounterBudget(v)
    if (price(x, ice, s) > budget && hostedBreakerCost(x, b, ice, s) <= budget)
      return plan(10, 'Install the stored breaker now and use its installation-turn bonus.')
    return skip
  }
  if (id === 'self_modifying_code' || id === 'simulchip' || id === 'arissana_rocha_nahu_street_artist') {
    const budget = encounterBudget(v)
    if (price(x, ice, s) <= budget) return
    const cost = id === 'simulchip' ? simulchipCost(x, ice, s)
      : id === 'self_modifying_code' ? encounterInstallCost(x, id, ice, s, 0)
      : arissanaCost(x, ice, s)
    if (cost <= budget) return plan(6 + 4 / (1 + cost), 'Install a program you can afford to use during this encounter.')
  }
  const clicks = cardHints[id]?.oncePerTurnBreakClicks
  if (clicks && a.kind === 'ability') {
    if (!iceEffects(ice, s, v).some(t => breakPriority(x, s!, t) >= 9)) return skip
    // A printed click break may clear the same stop more cheaply.
    if (v.actions.some(t => t.kind === 'runner-ability' && t.breakCount &&
        (t.clickCost ?? Infinity) <= clicks && !t.creditCost)) return skip
    const index = s?.ice.indexOf(ice) ?? -1
    if (x.opponent?.list && s && index >= 0 && unbroken.every(t => t.subEffect?.end === 'run' && Object.keys(t.subEffect).length === 1)) {
      if (unbroken.length > (a.breakCount ?? 1) && price(x, ice, s) > encounterBudget(v)) return skip
      // Losing a clean run is safe. Quote the remaining layers, with
      // the click payment spent and the tool unavailable, before buying
      // the breach. A known prize, a run payout or several new cards
      // can justify clicks we'd otherwise use on setup.
      const runner = { ...v.runner, clicks: v.runner.clicks - clicks }
      const next = { ...x, v: { ...v, runner }, m: { ...x.m, usedTools: [...x.m.usedTools ?? [], b.uid] } }
      const payoff = run(next, { ...s, ice: s.ice.slice(0, index) }, v.runSource?.id ?? x.m.runCard)
      const rebate = clickIncome(v, clicks) * (v.runner.credits < 8 ? 1 : 0.5)
      if (payoff.score + rebate < 2.5 * clicks) return skip
    }
    return plan(4.9, protection)
  }
  if (a.breakCount !== undefined) {
    if (a.kind === 'runner-ability') {
      if (x.hard && !a.creditCost && !iceEffects(ice, s, v).some(t => breakPriority(x, s!, t) >= 9)) return skip
      return plan(5, protection)
    }
    const costly = id === 'revolver' && a.abilityMode === 'trash'
    const free = a.creditCost === 0 || (cardHints[id]?.discount?.kind === 'break' && !cardHints[id]?.discount?.gripPump)
    const count = Math.min(a.breakCount, unbroken.length, 5)
    const reason = ice.id === 'afshar' && s?.id === 'hq' && ice.subs?.length === 2 && endsRun(ice.subs[1])
      ? 'Afshar allows a single break at HQ. Use it on the last subroutine.' : protection
    return plan((free ? 17 : costly ? 1 : 8) + count * 0.21 - 0.08 * (a.creditCost ?? 0), reason)
  }
  if (
    classes[id] &&
    supports(id, ice) &&
    strength(b) < strength(ice) &&
    a.dynamic === 'pump' && breaksNeeded(ice, s)
  ) {
    const all = breakCost(x, b, ice, s, x.m.runCard)
    const budget = encounterBudget(v)
    const partial = x.opponent?.list && all > budget && iceEffects(ice, s, v).some(t =>
      t?.core || t?.trash || t?.installFrom && breakPriority(x, s!, t) >= 9)
    const limited = Number.isFinite(all) && !partial ? all : breakCost(x, b, { ...ice, subs: [unbroken[0]] }, s)
    if (limited <= budget)
      return plan(
        a.abilityMode === 'threat-pump' ? 16 : 6 - 0.08 * limited,
        'Reach the strength required to use this breaker.',
      )
  }
}
