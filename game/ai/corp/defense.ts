import { breakPool, type Quote, spend } from '../breakDiscounts.ts'
import { fundBreak } from '../breakerPayments.ts'
import { advancedDamage, passTag, printedToll, runStartIce, stopsOnRez } from '../iceConditions.ts'
import { cards } from '../../catalog.ts'
import { cardHints, icePreview } from '../../registry.ts'
import type { Action, Face, Server, SubEffect } from '../../types.ts'
import type { Context } from '../context.ts'
import { gripChance } from '../opponent.ts'
import { programPrice } from '../runner/programs.ts'
import { bypassBlocked, breakDrain, breakReserve, classes, encounterDrain, encounterFee, encounterInstallCost, firstEncounter, heapSwapCost, heapEncounterCost, markedBypassCost, hostedBypassCost, iceClicks, iceEffects, iceFee, iceStrength, inwardSwap, iceTypes, openIce, planBreak, poolDrain, removeIce, whitespaceLoss } from '../encounters.ts'
import { breakerFunds, contestBank, extraRunnerClicks } from '../runEconomy.ts'
import { accessDamage, runFunding } from '../runner/targets.ts'
import { counters, iceBlank, isAgenda, remote, spec, threat } from '../shared.ts'

// The current legal quote includes modifiers such as Tread Lightly.
export function rezPrice(a: Action, f?: Face) {
  return a.creditCost ?? spec(f).cost ?? 0
}

export const trap = (p: Face) => !!spec(p)?.subtypes.includes('ambush')

export function availableForfeits(x: Context) {
  let available = x.v.corp.scored.filter(t => !cardHints[t.id!]?.noForfeit).length
  for (const s of x.v.servers) for (const t of s.ice)
    if (t.rezzed && !iceBlank(t) && cardHints[t.id!]?.replacesForfeit) available++
  return available
}

// Free rezzes from a card effect use the offered choices. On an
// ordinary approach, the Corp must also afford non-credit costs.
export function canPayForIce(x: Context, ice: Face, forfeits = 0) {
  if (ice.rezzed) return true
  const rule = cardHints[ice.id!]
  if (rule?.forfeitToRez) return availableForfeits(x) > forfeits
  const type = rule?.derezToRez
  return !type || x.v.servers.some(s => s.ice.some(t => t.rezzed && iceTypes(t).includes(type)))
}

function tagOnPass(x: Context, ice: Face) {
  return x.opponent?.list && x.m.corpStyle?.punish && !iceBlank(ice) && cardHints[ice.id!]?.runTag === 'passWithoutDecoder'
}

// Unlike an end-the-run, these traces can be ignored. Clearing a tag
// matters much less once the Runner is floating several or can win now.
function softTagRow(row?: SubEffect) {
  return row && Object.keys(row).every(k => k === 'tag' || k === 'credit')
}

// Keep hybrid ice out of the discount. A printed trace can have a
// second effect, and another card may grant an actual stop.
export function tagLayer(ice: Face) {
  const id = ice.id!, print = icePreview[id]
  if (!print || print.encounterLoss || cardHints[id]?.stopPerTagAtThreat || iceBlank(ice)) return false
  const forced = cardHints[id]?.runTag === 'encounter'
  if (!forced && !print.subs.some(row => row.tag)) return false
  if (!print.subs.every(row => (forced || row.tag || row.credit) && softTagRow(row))) return false
  return !ice.subs || ice.subs.every(t => !t.subEffect || softTagRow(t.subEffect))
}

export function tagStop(x: Context, s: Server, cash: number) {
  return x.roots.some(f => cardHints[f.id!]?.spendTagToStopOtherServer && !s.root.includes(f) &&
    !f.suppressed && (f.rezzed || cash >= (spec(f).cost ?? 0))) ||
    s.ice.some(f => (cardHints[f.id!]?.stopPerTagAtThreat ?? Infinity) <= threat(x.v) &&
      !iceBlank(f) && (f.rezzed || cash >= iceFee(x, f, s)))
}

// Which outer rezzes can wait when two defenses compete for cash?
// Don't defer a lethal hit, a rez trigger or a break that spends a
// limited resource the Runner may also need on the inner layer.
export function canDefer(x: Context, ice: Face, s: Server, cash: number) {
  const print = icePreview[ice.id!]
  if (!print || print.onRez || print.encounterLoss || encounterFee(ice)) return false
  if (tagLayer(ice)) return !tagStop(x, s, cash)
  const rows = iceEffects(ice, s, x.v)
  if (!rows.length) return false
  if (rows.every(e => e?.damage && Object.keys(e).length === 1)) {
    const hits = rows.reduce((n, e) => n + e!.damage!, 0)
    const access = s.root.reduce((n, t) => n + accessDamage(x, t.id!, t), 0)
    return hits + Math.max(1, access) < x.v.runner.hand.length && !x.m.corpStyle?.lethal
  }
  if (!rows.every(e => e?.end === 'run' && Object.keys(e).length === 1)) return false
  const pass = planBreak(x, ice, s, x.v.runSource?.id)
  return pass.cost <= Math.min(1, x.v.runner.credits) && !pass.grip && !Object.keys(pass.used).length
}

// Check each payable layer. A more expensive wall we cannot afford
// shouldn't hide a cheaper stop we can still keep live.
export function losesStop(x: Context, s: Server, layers: Face[], before: number, after: number) {
  return layers.some(t => {
    if (t.rezzed || !canPayForIce(x, t)) return false
    const fee = iceFee(x, t, s)
    return fee <= before && fee > after &&
      iceEffects(t, s, x.v).some(row => row?.end === 'run' || row?.noSteal) && iceThreat(x, t, s) >= 3 &&
      !installAnswer(x, s, t, x.v.runner.credits) && !canBypass(x, t, s)
  })
}

function tagDeterrent(x: Context, ice: Face, alreadyTagged = false) {
  if (!tagLayer(ice)) return
  const r = x.v.runner
  if ((r.tags ?? 0) >= 2 || r.points + 3 >= r.goal || alreadyTagged) return 0.4
  if (r.tags || !x.m.corpStyle?.punish) return 1
  return cardHints[ice.id!]?.runTag === 'encounter' ? 3 : 2
}

type Passage = Quote & { loss?: number; early?: number }

function passage(x: Context, ice: Face, s: Server, pool = breakPool(x), rezBudget = Infinity, via = ''): Passage {
  if (!tagOnPass(x, ice)) {
    const broken = planBreak(x, ice, s, via, pool, { rezBudget })
    if (encounterFee(ice)) broken.cost += encounterFee(ice)
    const bypass = Math.min(markedBypassCost(x, ice, s), x.opponent?.list ? hostedBypassCost(ice, s) : Infinity)
    if (bypass < broken.cost) return { cost: bypass, used: {}, grip: 0 }
    const before = encounterDrain(ice)
    if (!Number.isFinite(broken.cost)) {
      const heap = heapEncounterCost(x, ice, s)
      if (Number.isFinite(heap)) return { cost: heap + encounterFee(ice), used: {}, grip: 0, loss: before + breakDrain(ice, s), early: before }
      // A layer with only pool losses can be passed without a breaker.
      const rows = iceEffects(ice, s)
      if (rows.length && rows.every(fx => fx?.creditLoss && Object.keys(fx).every(k => k === 'creditLoss' || k === 'credit')))
        return { cost: 0, used: {}, grip: 0, loss: before + rows.reduce((n, fx) => n + fx!.creditLoss!, 0) }
      return broken
    }
    const loss = before + breakDrain(ice, s)
    return loss ? { ...broken, loss, early: before + breakReserve(x, ice, s, via, broken) } : broken
  }
  // A basic clear costs two credits and a click. A non-decoder break
  // still concedes the tag. Preserve paid tools when taking the tag is cheaper.
  const breakers = x.breakers.filter(f => spec(f).subtypes.includes('decoder'))
  const tools = pool.tools.filter(t => t.rule.kind === 'weaken')
  const clean = planBreak({ ...x, breakers }, ice, s, via, { ...pool, tools }, { rezBudget })
  return clean.cost <= 3 ? clean : { cost: 3, used: {}, grip: 0 }
}

// Only losses before the last required payment can prevent passage.
// Run credits pay first. If they cover every activation, no cash is
// required. A larger pool can still lose credits after the last break.
function lossBudget(x: Context, s: Server, via: string, toll: number, losses: number, beforeLastPayment: number) {
  const funding = runFunding(x.v, s, via)
  const reserve = toll > funding ? beforeLastPayment : 0
  return { reserve, tax: Math.max(reserve, poolDrain(losses, x.v.runner.credits, funding, toll)) }
}

// On the Corp turn, the Runner can cash out visible income before
// spending their last click on the run. Mid-run only the live pool counts.
function approachBank(x: Context) {
  const { v } = x
  return v.active === 'corp' && !v.run ? contestBank(v, 3) : v.runner.credits
}

// Judge the *passage*, not the printed rez cost. In particular, a tax
// that can be taken as damage is not a wall against a full grip.
export function iceThreat(x: Context, f: Face, s: Server, cost?: number) {
  const r = x.v.runner
  if (!canPayForIce(x, f)) return 0
  if (stopsOnRez(x, f)) return 9
  if (cost === undefined) {
    const quote = passage(x, f, s)
    cost = quote.cost
    if (quote.loss) cost += lossBudget(x, s, '', cost, quote.loss, quote.early ?? 0).tax
  }
  const threat = Math.min(9, cost)
  const toll = printedToll(x, f, x.v.active === 'corp' ? 3 : x.v.runner.clicks)
  if (toll) return Math.min(threat, toll.cost + toll.risk)
  const deterrent = tagDeterrent(x, f)
  if (deterrent !== undefined) return cardHints[f.id!]?.runTag === 'encounter' ? deterrent : Math.min(deterrent, threat)
  if (tagOnPass(x, f)) return threat
  if (iceBlank(f) && (f.id === 'n_pot' || spec(f).subtypes.includes('bioroid')) &&
      iceEffects(f, s).some(fx => fx?.end)) return threat
  switch (f.id) {
    case 'data_raven':
      return iceBlank(f) ? Math.min(threat, 0.9) : (x.m.corpStyle?.punish ? 4 : 2.5)
    case 'kakugo':
      return iceBlank(f) ? threat : threat + 1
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
      return Math.min(threat, whitespaceLoss(approachBank(x)))
    case 'n_pot': {
      // Even without a decoder the Runner can pay 3 per live subroutine.
      const level = Math.max(x.v.corp.points, r.points)
      return Math.min(threat, level >= 4 ? 9 : level >= 2 ? 6 : 3)
    }
    case 'ping':
      return threat + (!f.rezzed ? 0.6 : 0)
    case 'sandstone':
      return Math.max(1, threat - 0.75)
    case 'envelopment':
      return f.rezzed && !counters(f, 'power') ? 0 : threat
    default: {
      const effects = iceEffects(f, s, x.v)
      if (spec(f).subtypes.includes('bioroid')) return Math.min(threat, 3.5)
      if (effects.some(fx => fx?.noSteal || fx?.end && fx.end !== 'unless')) return threat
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
export function serverDefense(x: Context, s: Server, budget: number, bypass?: Face, pool = breakPool(x), via = '') {
  let clickBreak: { clicks: number; tax: number; required: boolean } | undefined
  const contest = x.opponent?.list && x.v.active === 'corp' && !x.v.run && remote(s)
  const startingGrip = pool.grip
  let breakerBank = breakerFunds(x.v)
  // Spend each recurring pool once. Unspent ice money cannot pay for
  // the upgrade in the root or an agenda advancement.
  let iceBank = x.roots.reduce((n, f) => n +
    (f.rezzed && !f.suppressed && cardHints[f.id!]?.recurringForIceRez ? counters(f, 'credit') : 0), 0)
  const bypassRule = cardHints[via]?.bypassDuringRun
  let encountered = false, forfeits = 0, firstRez = true
  let damageTax = 0, hits = 0, doomTag = false
  let removal = 0
  let losses = 0, beforeLastPayment = 0, guaranteedLoss = 0
  let tax = 0,
    toll = 0,
    paid = 0,
    stop = false,
    tagged = false
  for (let i = s.ice.length - 1; i >= 0; i--) {
    if (!canPayForIce(x, s.ice[i], forfeits)) continue
    const layer = x.v.run ? s.ice[i] : runStartIce(s.ice[i], via)
    const ice = encountered ? layer : firstEncounter(x, layer)
    const price = ice.rezzed ? 0 : x.opponent?.list || ice.id?.startsWith('reboot_') ||
      cardHints[x.v.runner.identity.id!]?.firstIceTax ? iceFee(x, ice, s, firstRez) : (spec(ice).cost ?? 0)
    const fee = Math.max(0, price - iceBank)
    if (budget - paid < fee || (via === 'blackmail' && !ice.rezzed)) continue
    const skip = bypassRule === 'innermost' ? i === 0 : bypassRule === 'firstEncounter' && !encountered
    if (!x.easy && fee && i && !skip && budget !== Infinity &&
        losesStop(x, s, s.ice.slice(bypassRule === 'innermost' ? 1 : 0, i), budget - paid, budget - paid - fee) &&
        canDefer(x, ice, s, budget - paid - fee)) continue
    if (!ice.rezzed && cardHints[ice.id!]?.forfeitToRez) forfeits++
    if (!ice.rezzed) firstRez = false
    iceBank -= price - fee
    if (x.opponent?.list && !ice.rezzed && cardHints[ice.id!]?.purgeOnRez)
      for (const tool of pool.tools) if (tool.rule.counter === 'virus') tool.uses = 0
    encountered = true
    if (passTag(ice, budget - paid - fee)) tagged = true
    if (stopsOnRez(x, ice)) {
      paid += fee
      tax += 9
      stop = true
      continue
    }
    if (skip && !bypassBlocked(ice, s)) {
      paid += fee
      continue
    }
    // A removal still costs the Corp the rez. Spend its counters only
    // once and leave the remaining layers and root defenses in place.
    if (s.ice[i] === bypass) {
      const answer = canBypass(x, ice, s) ? { cost: 0, used: {} }
        : removeIce(x, ice, s, x.v.runner.credits + 3, pool)
      if (answer) {
        spend(pool, answer.used)
        removal = answer.cost
        tax += answer.cost
        paid += fee
        continue
      }
    }
    if (advancedDamage(ice) && !Number.isFinite(markedBypassCost(x, ice, s))) {
      if (pool.grip < advancedDamage(ice)) stop = true
      pool.grip = Math.max(0, pool.grip - advancedDamage(ice))
      tax += advancedDamage(ice)
    }
    const { cost: full, used, grip, loss = 0, early = 0 } = passage(x, ice, s, pool, budget - paid - fee, via)
    const payment = fundBreak(x, ice, s, via, full - encounterFee(ice), breakerBank)
    const cost = payment ? encounterFee(ice) + payment.pool : full
    // A single live stop need not secure a scoring server. Reuse
    // the Runner's limited inventory and subtract the Corp's promised
    // rez money before comparing the two banks for a Nexus trace.
    if (!Number.isFinite(cost) && !iceClicks(ice) && x.v.rig.some(t =>
      t.id === 'security_nexus' || t.id === 'always_be_running' || t.id === 'endless_hunger')) {
      const corp = { ...x.v.corp, credits: Math.max(0, Math.min(budget, x.v.corp.credits) - paid - fee) }
      const clicks = (x.v.active === 'corp' ? 3 : x.v.runner.clicks) - (clickBreak?.clicks ?? 0)
      const alternative = openIce({ ...x, v: { ...x.v, corp } }, ice, s, clicks, approachBank(x) - toll - losses, pool)
      if (alternative && !alternative.install && !alternative.damage && !alternative.tags) {
        spend(pool, alternative.used)
        paid += fee
        toll += alternative.cost
        losses += alternative.drain ?? 0
        tax += alternative.cost + alternative.risk
        if (alternative.clicks) {
          clickBreak ??= { clicks: 0, tax: 0, required: true }
          clickBreak.clicks += alternative.clicks
          clickBreak.tax += alternative.risk
          clickBreak.required = true
        }
        continue
      }
    }
    const tagPrice = tagDeterrent(x, ice, tagged)
    if (tagPrice !== undefined && (cardHints[ice.id!]?.runTag === 'encounter' || cost >= tagPrice)) {
      // This route accepts the tag and saves its limited tools for
      // the inner ice. The tag can still fund a paid run stop.
      paid += fee
      tax += tagPrice
      tagged = true
      continue
    }
    if (ice.id === 'whitespace') {
      const cash = approachBank(x) - losses - Math.max(0, toll - runFunding(x.v, s, via))
      const drain = whitespaceLoss(cash)
      if (drain < cost) {
        paid += fee
        losses += drain
        guaranteedLoss = losses
        continue
      }
    }
    const value = loss || ice.id === 'whitespace' ? Math.min(cost, 9) : iceThreat(x, ice, s, cost)
    spend(pool, used, grip)
    // Even a free passage can consume a tool needed farther in.
    breakerBank -= payment?.used ?? 0
    if (!value && !loss && !payment?.used && !grip && !Object.keys(used).length) continue
    paid += fee
    // Keep damage as a deterrent when placing ice. For an agenda
    // contest, also price a route that lets every plain damage sub fire.
    if (contest && value && !iceClicks(ice)) {
      const effects = iceEffects(ice, s)
      if (ice.id === 'doomscroll' && effects.length === 3 && effects[0]?.tag &&
          effects[1]?.damage === 1 && effects[2]?.damage === 2) {
        hits += tagged || doomTag || x.v.runner.tags ? 3 : 1
        doomTag = true
        damageTax += value
      } else if (effects.length && effects.every(e => e?.damage && Object.keys(e).length === 1)) {
        hits += effects.reduce((n, e) => n + e!.damage!, 0)
        if (ice.id === 'anemone' && !ice.rezzed) hits += 2
        damageTax += value
      }
    }
    const tag = !iceBlank(ice) && cardHints[ice.id!]?.runTag
    if (tag === 'encounter' || (!ice.rezzed && tag === 'rez') ||
        (tag === 'passWithoutDecoder' && !x.breakers.some(f => spec(f).subtypes.includes('decoder'))) ||
        (!Number.isFinite(cost) && iceEffects(ice, s).some(fx => fx?.tag))) tagged = true
    tax += value
    // Keep the usual deterrence score, but let a full-turn forecast
    // budget clicks for the subs that would prevent a winning steal.
    if (iceClicks(ice) && value && x.opponent?.list) {
      const stops = iceEffects(ice, s, x.v).filter(e => e?.end || e?.noSteal).length
      clickBreak ??= { clicks: 0, tax: 0, required: false }
      clickBreak.clicks += iceClicks(ice, stops)!
      clickBreak.tax += value
      clickBreak.required ||= !!stops && !Number.isFinite(cost)
    }
    // Damage, tags and the option to click through a bioroid can all
    // deter a run without taking credits out of the Runner's next turn.
    if (cost > 0 && Number.isFinite(cost) && !iceClicks(ice) &&
        (ice.id === 'whitespace' || iceEffects(ice, s).some(fx => fx?.end === 'run' || (loss && fx?.end === 'unless')))) {
      toll += Math.min(cost, value)
      beforeLastPayment = losses + early
    }
    losses += loss
    while (i && Number.isFinite(cost)) {
      const swap = inwardSwap(x, ice, s.ice[i - 1], s, via, pool)
      if (swap === undefined) break
      toll += swap
      tax += swap
      i--
    }
    if (value >= 7 && !Number.isFinite(cost)) stop = true
  }
  if (losses) {
    const loss = lossBudget(x, s, via, toll, losses, beforeLastPayment)
    tax += Math.max(loss.tax, guaranteedLoss)
    toll += loss.reserve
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
    const serverTax = !t.suppressed && cardHints[t.id!]?.serverTax
    if (serverTax) {
      const passes = (serverTax.perIce ?? 0) * s.ice.length
      // Kampala trashes itself after collecting the initiation fee.
      // Only repeatable payments are tolls across multiple breaches.
      toll += passes
      tax += passes + (x.v.run ? 0 : (serverTax.credits ?? 0) + (serverTax.net ?? 0) + (serverTax.clicks ?? 0) * 1.5)
      paid += fee
    }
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
  // An extra tag can close the route altogether. Grip spent on
  // strength elsewhere on the route cannot absorb damage too.
  const absorb = damageTax && !x.roots.some(f => cardHints[f.id!]?.spendTagToStopOtherServer) &&
    !s.ice.some(f => f.id === 'starlit_knight')
    ? { tax: damageTax, grip: hits + startingGrip - pool.grip } : undefined
  return { tax, toll, paid, stop, ...(absorb && { absorb }), ...(removal ? { removal } : {}), ...(choice && { choice }), ...(clickBreak && { clickBreak }) }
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
      if (Number.isFinite(cost) && (guard.stop || cost < guard.tax)) guard = { ...guard, stop: false, tax: cost, toll: 0, absorb: undefined }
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

// A search or a heap swap helps only if the accessible pile contains
// an answer. Conservatively allow the Runner to clear memory for it.
function installAnswer(x: Context, s: Server, ice: Face, bank: number) {
  const { rig, runner } = x.v
  const answers = (id: string, setup: number) => {
    if (setup > bank) return false
    const bypass = cardHints[id]?.bypassIce
    if (bypass) return threat(x.v) >= bypass.removeAtThreat || iceStrength(x.v, ice, s) <= bypass.powerLimit
    if (id === 'physarum_entangler') return !spec(ice).subtypes.includes('barrier')
    return encounterInstallCost(x, id, ice, s, setup) <= bank
  }
  const active = rig.filter(t => !t.suppressed && !t.facedown)
  const chips = active.filter(t => cardHints[t.id!]?.heapSwapDiscount !== undefined)
  const heap = chips.length && active.some(t => spec(t)?.type === 'program')
    ? [...runner.discard, ...active].filter(t => spec(t)?.type === 'program') : []
  const search = [...active, ...heap].find(t => cardHints[t.id!]?.stackSearchCost !== undefined)
  if (search && runner.deck && x.opponent?.list) {
    const fee = cardHints[search.id!]!.stackSearchCost!
    for (const id in x.opponent.list) {
      if (cards[id].type === 'program' && cardHints[id]?.stackSearchCost === undefined &&
          x.opponent.possible(id) && answers(id, fee + programPrice(x.v, id))) return 2
    }
  }
  let passes = 0
  for (const f of heap) {
    if (cardHints[f.id!]?.stackSearchCost !== undefined || !answers(f.id!, heapSwapCost(chips[0].id!, f))) continue
    // Reinstalling Propeller gives four counters, each worth +2
    // strength for one encounter. A second trip may still cost clicks.
    if (f.id !== 'propeller' || chips.length > 1 || iceStrength(x.v, ice, s) <= 4) return 2
    passes = 1
  }
  return passes
}

// The first approach can concede an access lock. To steal on a
// subsequent attempt the Runner has to break those subroutines too.
export function bioroidClicks(x: Context, s: Server, f: Face, bank = x.v.runner.credits + 3) {
  if (!iceClicks(f)) return
  const effects = f.rezzed && f.subs ? f.subs.map(t => t.subEffect) : iceEffects(f, s)
  const stops = effects.filter(e => e?.end === 'run' || e?.noSteal)
  if (!stops.length || canBypass(x, f, s) || hostedBypassCost(f, s) <= bank ||
      removeIce(x, f, s, bank)) return
  // A tool that can only break the last subroutine can still open the room.
  const gate = { ...f, rezzed: true, subs: stops.map(subEffect => ({ subEffect, label: '', broken: false, fired: false })) }
  if (Number.isFinite(planBreak(x, gate, s).cost) || gripAnswerRisk(x, gate, s) >= 0.5) return
  const answers = installAnswer(x, s, gate, bank)
  if (answers === 2) return
  const pass = iceClicks(f, stops.filter(e => e?.end === 'run').length)!
  const steal = iceClicks(f, stops.length)!
  return { single: answers ? 0 : steal, first: answers ? 0 : pass, repeat: answers ? pass : steal }
}

// LEO can stop the run after the last encounter. Sacrifice the
// bioroid that gives up the fewest required clicks on the retry.
export function blocksByClicks(x: Context, s: Server, agenda: Face, budget: number) {
  const { corp, runner, rig } = x.v
  if (!x.opponent?.list || !s.ice.some(f => iceClicks(f))) return false
  const sacrifice = !corp.identity.suppressed && cardHints[corp.identity.id!]?.trashToStop
  const steal = cardHints[agenda.id!]?.stealCost?.clicks ?? 0
  const available = 4 + extraRunnerClicks(rig)
  let once = 1 + steal, twice = 2 + steal
  let lost = sacrifice && s.root.some(f =>
    f.rezzed && spec(f).type === 'upgrade' && spec(f).subtypes.includes(sacrifice)) ? 0 : Infinity
  const bank = runner.credits + available - 1
  for (let i = s.ice.length - 1; i >= 0; i--) {
    const f = s.ice[i], fee = f.rezzed ? 0 : iceFee(x, f, s)
    if (f.suppressed || fee > budget || !canPayForIce(x, f)) continue
    budget -= fee
    const clicks = bioroidClicks(x, s, f, bank)
    once += clicks?.single ?? 0
    twice += (clicks?.first ?? 0) + (clicks?.repeat ?? 0)
    if (sacrifice && spec(f).subtypes.includes(sacrifice) &&
        (clicks || ((f.rezzed || iceThreat(x, f, s) >= 2) && !removeIce(x, f, s, bank))))
      lost = Math.min(lost, clicks?.repeat ?? 0)
  }
  return Math.max(once, twice - lost) > available
}
