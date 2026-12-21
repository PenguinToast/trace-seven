import { bindRun } from './declarations.ts'
import { defendedBreach } from './accessDefense.ts'
import { hasRootRezzes, rootRezzes } from '../serverSteal.ts'
import { projectRun } from './passage.ts'
import { forcedPsiLoss } from '../psiDanger.ts'
import { runnerTraits } from '../traits.ts'
import { clickSteal } from './clickSteal.ts'
import { centralStep } from './rigPayoffs.ts'
import { leaveValue, paidTrash } from './payout.ts'
import { availableDraws, damageEngine, grinderRun } from './grinder.ts'
import { serverChoiceCost } from '../choiceCosts.ts'
import { flatlineBlocked } from '../historicalDamage.ts'
import { traceBoostNeeded } from '../trace.ts'
import { msg, serverName } from '../../engine/messages.ts'
import type { Message } from '../../engine/messageFormat.ts'
import { drainPayoff, historicalIncome, historicalRun } from './historical.ts'
import { baseDesign } from '../../reboot.ts'
import { advancedDamage, installDanger, installThreat, passTag, runStartIce, stopsOnRez } from '../iceConditions.ts'
import { afterRunIncome, clickIncome, breakerFunds, historicalAccess, successSite } from '../runEconomy.ts'
import { repeatsStop } from './retries.ts'
import { breakPool, spend, type BreakPool } from '../breakDiscounts.ts'
import { fundBreak } from '../breakerPayments.ts'
import { cards } from '../../catalog.ts'
import { cardHints, icePreview } from '../../registry.ts'
import { goal } from '../../story/setup.ts'
import type { Face, Server, SubEffect, View } from '../../types.ts'
import { afterimageAccess, capacitorCredits, capacitorLimit, expressCredits, salvageDiscount, slipstreamCredits } from '../../heist/systems.ts'
import type { Context } from '../context.ts'
import { afterInstall } from './reactiveInstall.ts'
import { dangerousAssets, systemReady, systemRun, upgradeValue } from './systems.ts'
import { bypassBlocked, breakDrain, breakReserve, classes, encounterDrain, encounterFee, markedBypassCost, firstEncounter, iceEffects, iceFee, baseIceStrength, inwardSwap, openIce, planBreak, poolDrain, whitespaceLoss } from '../encounters.ts'
import { eventStopRisk, decoderPassTag, fundedDecoder, opensRoute, risksHandLimit, risksPrograms, uncoveredIceShare } from './ice.ts'
import { accessWidth, canTakePoints, closingValue, hqDensity, raceChance } from './closing.ts'
import { remoteDenial, risksDrafter, scoreDenial } from './denial.ts'
import { contest, decisiveContest } from './contest.ts'
import { defenses, jointOdds, type Assessment, type RouteOdds } from './remoteOdds.ts'
export type { RouteOdds } from './remoteOdds.ts'
import { scoreWindow } from './scoreWindow.ts'
import { centralPrizes, pointsInReach } from './prizes.ts'
import { missionRun } from './mission.ts'
import { pinholeTarget } from './pinhole.ts'
import { canRecharge, coreCost } from './core.ts'
import {
  accessDamage, ambushBuffer, trashCredits, trashPoints, trashPrice, bypassCount, secondBypassClicks, canPayDamageToll, canRecover, centralBonus, centralRisk, clicksToClear, exposedAgenda, facingBangun, magistrateCost, stealFee,
  type StealBudget, payToll, possibleStealThreat, responseRisk, runBonus, runClicks, runFunding, runShield, scoreExposure, successDraw, suitable, tagDamage, fundedSteals, valuable, winningArchives,
} from './targets.ts'
import { bank, counters, has, iceBlank, isAgenda, plan, type Pick, type Plan, remote, skip, spec, threat } from '../shared.ts'

const incomeAssets = new Set(['nico_campaign', 'regolith_mining_license', 'public_health_portal', 'bladderwort'])

// Medium Skirmish can budget for cards it has seen and remember which
// card a limited breach missed. Hidden-card estimates stay on Hard.
const usesAccessHistory = (x: Context) => x.hard || (x.skirmish && !x.easy)

// These credits stay in the pool after the run, including a failed one.
const slipstreamIncome = (v: View, via: string) =>
  systemReady(v, 'slipstream') && cards[via]?.type === 'event' && cards[via].subtypes.includes('run') ? slipstreamCredits : 0

function extraAccesses(x: Context, via: string) {
  if (via === 'conduit') return counters(x.v.rig.find((f) => f.id === 'conduit'), 'virus')
  if (via === 'tailgate') return 2
  return via === 'jailbreak' ? 1 : 0
}

// Facedown and disposable installs survive the reset as Hunger fuel.
export function worthApocalypse(v: View) {
  const active = v.rig.filter(t => t.id && !t.facedown && t.id !== 'harbinger').length
  const enemy = v.servers.reduce((n, s) => n + s.root.length + s.ice.length, 0)
  return enemy >= Math.max(3, active + (cardHints[v.runner.identity.id!]?.installFacedown ? 0 : 2))
}

// A spare click after all three runs can install Jeitinho just in time
// for the turn-end trigger, or turn the sweep into a Deep Dive.
export function sweep(x: Context, s: Server, via: string, trashFee = 0, allowEater = false) {
  const { v } = x
  const ordinary = x.hard && !v.heist && !v.mission && x.runnerStyle().deepDive
  const done = ordinary ? v.centralRuns ?? ['hq', 'rd', 'archives'].filter(id => x.m.reached?.[id]) : v.heist?.centralRuns
  if (!done || remote(s) || done.includes(s.id)) return
  const r = v.runner, spare = runClicks(v, via) - (2 - done.length)
  const score = !ordinary && ((spare >= 0 && has(v.rig, 'jeitinho')) || (spare >= 1 && has(r.hand, 'jeitinho')))
  const payoff = spare >= 1 && r.hand.find(f => {
    const effect = cardHints[f.id!]?.allCentrals
    if (f.id === 'apocalypse') return worthApocalypse(v)
    if (effect === 'access' || effect === 'reward') return true
    return ordinary && effect === 'trash' && v.servers.reduce((n, site) => n + site.root.length + site.ice.length, 0) >= 2
  })
  if (!score && !payoff) return
  const reset = payoff && payoff.id === 'apocalypse'
  const dive = !!payoff && cardHints[payoff.id!]?.allCentrals === 'access'
  if (score && r.scored.filter(f => f.id === 'jeitinho').length === 2)
    return plan(26, 'Complete all three centrals to win with your third Jeitinho.')
  const full = done.length === 2 ? 17 : (s.id === 'archives' ? 7 : 9) + Number(dive)
  // Before spending a whole turn on this, price the remaining centrals.
  // Hosted run credits can cover only this server. Leave cash for Deep Dive.
  const reserve = payoff ? (cards[payoff.id!].cost ?? 0) : Number(!has(v.rig, 'jeitinho'))
  const income = cardHints[via]?.runIncome?.success ?? 0
  let budget = r.credits + slipstreamIncome(v, via) + (systemReady(v, 'express') ? expressCredits : 0) + income - reserve - trashFee
  if (v.phase === 'action' && cards[via]?.type === 'event') budget -= cards[via].cost ?? 0
  const pool = breakPool(x, r.hand.length - Number(!!reset) - Number(!!reset && via !== '' && v.phase === 'action'))
  let spareClicks = spare - 1, installed = false
  for (const site of v.servers) {
    if (remote(site) || done.includes(site.id)) continue
    const event = site.id === s.id ? via : ''
    const funding = event ? runFunding(v, site, event) : 0
    const layers = site.ice.length
    if (reset && repeatsStop(x, site, event)) return
    let toll = 0
    for (let i = layers - 1; i >= 0; i--) {
      const ice = site.ice[i]
      if (x.m.blockOuter && !ice.rezzed && i === layers - 1) continue
      if (i >= layers - bypassCount(v, event) && !bypassBlocked(ice, site)) continue
      if (!ice.rezzed) toll += reset && !v.corp.credits ? 0 : 2
      else {
        const held = reserve - (event ? income : 0)
        toll += encounterFee(ice)
        budget -= poolDrain(encounterDrain(ice), budget + held, funding, toll)
        // A successful run alone enables Apocalypse. Use this quote
        // only to plan the reset, never to promise a normal breach.
        const quote = planBreak(x, ice, site, allowEater && reset ? 'apocalypse' : event, pool)
        if ((reset || dive && x.opponent?.list) && !Number.isFinite(quote.cost)) {
          // A missing breaker need not stop the turn. Reserve the click
          // for the event, and never promise the same install twice.
          const pass = openIce(x, ice, site, spareClicks, budget - toll, pool)
          if (!pass || pass.installRisk || pass.damage || pass.tags || pass.clicks > spareClicks || (pass.install && installed)) return
          if (pass.install) installed = true
          if (pass.fetched) x = afterInstall(x, pass.fetched)
          toll += pass.cost
          budget -= poolDrain(pass.drain ?? 0, budget + held, funding, toll)
          spareClicks -= pass.clicks
          spend(pool, pass.used)
          continue
        }
        const early = poolDrain(breakReserve(x, ice, site, event, quote), budget + held, funding, toll)
        toll += quote.cost
        budget -= Math.max(early, poolDrain(breakDrain(ice, site), budget + held, funding, toll))
        spend(pool, quote.used, quote.grip)
      }
    }
    budget -= Math.max(0, toll - funding)
  }
  if (ordinary) {
    // Start on a productive central. Commit to an empty Archives only
    // once the other two runs have succeeded and the payoff is funded.
    if (budget < (dive ? magistrateCost(x) : 0) || (s.id === 'archives' && done.length < 2)) return
    if (reset)
      return plan([8, 11, 16][done.length], 'Use the three successful central runs this turn.')
    if (dive && x.opponent?.list && v.corp.deck && (threat(v) >= 4 || spareClicks > 0) &&
        (r.points >= 4 || canRecover(x, pool.grip - 1, budget, spareClicks)))
      return plan([4.5, 8, 14][done.length], 'Keep the remaining central runs and the follow-up access within reach.')
    return plan([2, 5, 14][done.length], 'Use the three successful central runs this turn.')
  }
  // A first Jeitinho alone is worth zero points. Preserve room for
  // economy and exposed agendas until a second payoff comes into reach.
  const bonus = budget < 0 || magistrateCost(x) ? [0, 2, 9][done.length]
    : dive || has(r.scored, 'jeitinho') ? full : [2, 4, 12][done.length]
  if (!bonus) return
  return plan(bonus, dive
    ? 'Run all three centrals. Save a click and 2 credits for Deep Dive.'
    : 'Hit all three centrals and have Jeitinho installed at turn end to score it.')
}

function runGrip(x: Context, via: string) {
  const { v } = x, r = v.runner
  const event = cards[via]?.subtypes.includes('run')
  const draw = cardHints[via]?.drawBeforeRun
  const grip = r.hand.length - (event && v.phase === 'action'
    ? 1 + coreCost(via) - (draw ? Math.min(draw, r.deck, availableDraws(x)) : 0) : 0)
  const shield = runShield(x)
  return { event, grip, shield, atAccess: grip + shield + successDraw(x) }
}

function targetValue(x: Context, s: Server, via: string, drain = false) {
  const { v, m, hard, easy } = x
  const { runner: r, corp: c } = v
  const mission = (v.mission || v.heist) && missionRun(x, s, via)
  // In prep, consider the live job and prize lanes, plus economy runs.
  // A random remote usually advances neither objective.
  if (v.heist && v.heist.job !== 'hq' && !mission &&
      (remote(s) || (via !== 'clean_getaway' && via !== 'bravado'))) return
  const { event, grip, shield, atAccess } = runGrip(x, via)
  if (via === 'pinhole_threading' && x.opponent?.list) {
    // Even an empty or already breached server can be the best entrance.
    // Value the other root only after pricing this route.
    if (!v.servers.some(t => t.id !== s.id && t.ice.length && t.root.length)) return
    return { grip, shield, atAccess, event, reward: 0, risk: 0, reason: '', repeat: false,
      extra: 0, charge: false, trashCost: 0, unknown: 0 }
  }
  // Charge for the ice on the approached server, but value the pile
  // actually breached. A run through an empty HQ can still reach R&D.
  const alternate = x.opponent?.list || cardHints[via]?.alternateAccess?.changesSuccess ? cardHints[via]?.alternateAccess : undefined
  const pile = alternate?.breach ?? s.id
  const count = m.runs?.[s.id] ?? 0
  const freshTop = hard && pile === 'rd' && m.freshRD
  const repeat = cardHints[via]?.bottomAccess ? false : alternate && pile === 'rd' ? m.freshRD === false
    : (x.opponent?.list && pile === 'rd' && m.freshRD === false) ||
      (count > 0 && (easy || m.reached?.[s.id]) && !freshTop)
  const unknown = s.root.filter((card) => !card.id && !m.checked?.includes(card.uid))
  const sequence = sweep(x, s, via)
  const first = !Object.values(m.runs ?? {}).some(Boolean)
  const added = cardHints[via]?.skipsCentralAccess ? 0 : historicalAccess(v, alternate ? x.server(pile)! : s, via, !!repeat)
  const payout = historicalIncome(x, successSite(v, s, via))
  const extra = added + (alternate ? (threat(v) >= (alternate.threat ?? 0) ? alternate.bonus : 0)
    : extraAccesses(x, via) + (v.heist?.systems?.repeatTargets?.includes(s.id) ? afterimageAccess : 0))
  const lone = remote(s) && s.root.length === 1 ? s.root[0] : undefined
  const hostile = v.heist?.systems && dangerousAssets.has(lone?.id ?? '')
  const asset = hard && v.heist?.job === 'hq' && (hostile || incomeAssets.has(lone?.id ?? '')) ? lone : undefined
  // Evidence only counts when the card leaves play. Budget for a visible
  // trash cost or reserve four credits when revisiting a checked remote.
  const evidenceCost = v.heist?.job === 'evidence' && !v.heist.pushing && lone &&
    !has(v.rig, 'gourmand') && !isAgenda(lone) && !m.agendas?.includes(lone.uid)
      ? spec(lone)?.trash ?? (m.checked?.includes(lone.uid) ? 4 : 0)
      : 0
  const prize = v.heist?.systemTarget
  const contract = prize?.status === 'installed' && prize.lane === s.id &&
    s.root.find(f => f.id === prize.id && spec(f).type === 'upgrade')
  // A lone, identified remote is worth revisiting only if we can pay
  // its trash cost. Express and Clean Getaway can still fund that access.
  const avoidTrash = lone?.id && cardHints[lone.id]?.accessOnly && !remoteDenial(x, s, lone)
  const knownTrash = !avoidTrash && usesAccessHistory(x) && lone && !isAgenda(lone) && !has(v.rig, 'gourmand') &&
    !has(v.rig, 'carnivore') && !v.rig.some(t => !t.suppressed && !t.facedown &&
      counters(t, 'virus') >= (cardHints[t.id!]?.trashOnAccessVirus ?? Infinity)) ? spec(lone)?.trash : undefined
  const fee = contract && !has(v.rig, 'gourmand') ? spec(contract).trash! : knownTrash ?? evidenceCost
  const price = knownTrash != null && lone ? trashPrice(x, lone, s) : fee
  const trashCost = price
    ? Math.max(0, price - trashCredits(v, lone) - (systemReady(v, 'salvage') ? salvageDiscount : 0))
    : 0
  let reward: number,
    reason: string | Message,
    risk = 0
  if (pile === 'rd' || pile === 'hq') {
    const matchPoint = r.points >= r.goal - 2 || c.points >= c.goal - 2
    const stable = grip >= 2 && !(r.credits < 5 && has(r.hand, 'sure_gamble'))
    // A finale's short decks and installed systems give early accesses
    // unusually high value. Ordinary matches can spend longer on setup.
    const pressure = hard && v.heist?.job === 'hq' && v.heist.systems && (matchPoint || stable)
    const emptyHQ = pile === 'hq' && !c.hand.length
    // A successful HQ run can unlock the scoring remote even if HQ
    // is empty. Inspect only the visible upgrade and public counters.
    const unlock = s.id === 'hq' && v.servers.some(site => remote(site) &&
      site.root.some(f => f.rezzed && !f.suppressed && cardHints[f.id!]?.locksRemoteUntilHQ) &&
      site.root.some(f => isAgenda(f) || !f.id && counters(f) > 0))
    const buildsWake = emptyHQ && pressure && !repeat &&
      systemReady(v, 'switchboard') && v.rig.some(f => f.id === 'wake_implant_v2a_jrj' && counters(f, 'power') < 3)
    if (!drain && !mission && !sequence && (pile === 'rd' ? !c.deck : emptyHQ && !buildsWake && !unlock)) return
    reward = (hard ? 3.65 : 4.3) + (pile === 'rd' ? 0.25 : 0)
    if (pile === 'hq' && has(v.rig, 'docklands_pass') && !repeat) reward += 1.8
    if (extra) reward += (hard ? 1.45 : 1.9) * Math.min(3, extra)
    if (via === 'conduit') reward += 0.8
    if (repeat) {
      // Conduit adds one fresh card each time. Ordinary R&D runs repeat the same card.
      if (!mission && pile === 'rd' && !extra && !(x.opponent?.list && (sequence || cardHints[via]?.matchCostLimit || pointsInReach(x, x.server('rd')!))) &&
          !['trick_shot', 'finality', 'stargate', 'keyhole', 'indexing'].includes(baseDesign(via)) && payout < 3)
        return
      reward = pile === 'rd' ? (extra || payout < 3 ? 4.2 : 0.4) : Math.max(payout >= 3 ? 1 : -Infinity, reward - count * (hard ? 2.7 : 2.3))
    }
    if (alternate) risk += alternate.clicks - 1
    if (unlock) reward += 8
    if (pressure && !emptyHQ) {
      // Central accesses are most valuable before the Corp layers ice.
      // HQ randomizes every breach, while a second plain R&D access
      // normally repeats the top card.
      if (!repeat) reward += (matchPoint ? 3 : 1.5) + (s.ice.length === 0 ? 2 : 0)
      else if (s.id === 'hq' && c.hand.length >= 2 && !s.ice.length)
        reward = Math.max(reward, (matchPoint ? 7 : 5.1) - (count - 1) * 1.3)
    }
    if (buildsWake) reward = 2.5
    if (drain) reward = unlock ? 8 : 0
    if (first && r.identity.id === 'zahya_sadeghi_versatile_smuggler') reward += 0.75
    reason =
      pile === 'rd'
        ? 'Get to R&D before the Corp draws its next agenda.'
        : 'HQ can hold agendas the Corp cannot safely install.'
    if (extra) reason = 'Several accesses in one breach improve your chance of finding an agenda.'
    if (buildsWake) reason = 'Collect Switchboard credits and charge WAKE for a deeper R&D breach.'
    if (freshTop) reason = 'The top card left R&D. Breach again to see a fresh card.'
  } else if (s.id === 'archives') {
    // Success may have paid out instead of breaching. Check unrevealed
    // cards again, and let run events earn their own rewards.
    if (repeat && !mission && payout < 3 &&
        !(x.skirmish && (event || c.discard.some(f => !f.id || isAgenda(f))))) return
    reward = ['maintenance_access', 'privileged_access'].includes(via) || cardHints[via]?.alternateAccess
      ? 0.4
      : c.discard.some(isAgenda)
        ? 18
        : c.discard.some((f) => !f.id)
          ? 3.4
          : 0.4
    reason = 'A single successful breach lets you check every card in Archives.'
  } else {
    // Adrian Seis can be the only card accessed on a successful run.
    // Once it is gone, allow one more attempt at the unchecked card.
    const retry = count === 1 && unknown.length === 1
    if (repeat && !mission && !(usesAccessHistory(x) && lone && (isAgenda(lone) || hostile || retry))) return
    if (s.root.some((f) => isAgenda(f) || m.agendas?.includes(f.uid))) reward = 20
    else if (unknown.length) {
      const placed = Math.max(...unknown.map((f) => counters(f)))
      reward = (easy ? 4 : hard ? 9.5 : 8.8) + (placed ? (hard ? 5 : 3) : 0)
      // With a registered list the same threat estimate drives drawing,
      // target selection and the final safety check after paying for ice.
      const need = x.opponent?.list ? ambushBuffer(x, s) : 2 + placed
      const weight = m.beliefWeight ?? 12
      if (hard && weight) {
        // A strong read never removes the danger of a lethal ambush.
        const probability = x.opponent?.list && s.ice.length ? scoreWindow(x, s).agenda : x.agendaProbability(s)
        const premium = weight * (probability - 0.55)
        reward += atAccess < need ? Math.min(0, premium) : premium
      }
      // Against Demolition, waiting lets an advanced Clearinghouse fire.
      const demolition = v.heist?.systems && v.heist.job === 'hq' && v.heist.plan === 'demolition'
      if (!easy && !demolition && atAccess < need && r.deck > 0 && need <= r.handSize + 2)
        risk += hard ? 15 : 11
    } else if (
      s.root.some((f) => ['nico_campaign', 'regolith_mining_license', 'clearinghouse'].includes(f.id ?? ''))
    ) {
      reward = hard && (r.credits >= 3 || trashCost === 0) ? 4.8 : 1.5
    } else {
      const value = Math.max(0, ...s.root.map((f) => valuable(f.id || '', true)))
      if (!value && !mission && !s.root.some(f => f.id && cardHints[f.id]?.accessOnly)) return
      reward = value * (x.runnerStyle().trash ? 0.95 : 0.75)
      if (r.credits < 3 && trashCost !== 0 && !has(v.rig, 'gourmand')) reward -= 2
    }
    reason = unknown.length
      ? 'Check this remote before the Corp can score. A facedown card could also be an ambush.'
      : 'Breach the remote to take its agenda or cut off the Corp’s income.'
    const denial = lone && remoteDenial(x, s, lone)
    if (denial && !risksDrafter(x, s, via)) {
      reward += denial
      reason = 'Clear an iced remote to weaken the Corp’s operations.'
    }
    if (hard && !v.heist && lone?.id && incomeAssets.has(lone.id) && c.credits < 8 &&
        (!lone.counters?.credit || lone.counters.credit > 3)) reward += 2.2
    if (asset && hostile) {
      reward = asset.id === 'clearinghouse' && counters(asset) >= r.hand.length ? 23 : 13
      reason = asset.id === 'magistrate_revontulet'
        ? 'Trash Magistrate Revontulet to save 3 credits on every steal.'
        : 'Trash this asset before the Corp can use it against you.'
    } else if (asset) {
      // A rich Corp or a nearly empty campaign makes denial less urgent.
      if (c.credits >= 8) reward -= 3
      if (asset.counters?.credit && asset.counters.credit <= 3) reward -= 2
      if (!m.success && has(v.rig, 'cacophony')) {
        reward += 2
        reason = 'Trash this income asset to charge Cacophony.'
      }
    }
  }
  if (v.heist?.job === 'hq' && hard && !repeat && !remote(s)) {
    const threat = Math.max(0, ...s.root.map(f => upgradeValue(v, f.id ?? '') ?? 0))
    if (threat >= 7) {
      reward += 3
      reason = 'Access this central and trash its upgrade to switch off the Corp’s advantage.'
    }
  }
  if (mission && mission.score >= reward) {
    reward = mission.score + (extra ? 0.45 : 0)
    reason = mission.reasonMessage ?? mission.reason
  }
  if (v.heist?.job === 'hq' && !repeat && !remote(s)) {
    const wake = v.rig.find(f => f.id === 'wake_implant_v2a_jrj')
    if (wake) {
      if (s.id === 'hq' && counters(wake, 'power') < 3) reward += 1.5
      if (s.id === 'rd') reward += 1.8 * Math.min(3, counters(wake, 'power'))
    }
    if (s.ice.some(t => t.hosted?.some(f => f.id === 'pichacao'))) reward += 1.5
    if (sequence) {
      reward += sequence.score
      reason = sequence.reason
    } else if (!v.heist.centralRuns && has(v.rig, 'jeitinho') && !m.reached?.[s.id]) {
      const needed = ['rd', 'hq', 'archives'].filter(id => !m.reached?.[id]).length
      const win = r.scored.filter(f => f.id === 'jeitinho').length === 2
      // Let a useful run start the sequence. Prefer Archives last when
      // the other two centrals still offer a chance at agenda points.
      if (runClicks(v, via) >= needed - 1 && (win || needed === 1 || (needed === 2 && s.id !== 'archives'))) {
        reward += win ? 25 : needed === 1 ? 17 : 7
        reason = 'Make successful runs on the three centrals this turn to score Jeitinho.'
      }
    }
  }
  if (!v.heist && sequence) {
    reward += sequence.score
    reason = sequence.reason
  }
  // At low cash prefer charging Coalescence. Padma charges at run start,
  // early enough to fund the first encounter.
  const charge = s.id === 'rd' && !count && canRecharge(x) &&
    v.rig.some(f => f.id === 'coalescence' && counters(f, 'power') > 0)
  if (charge) {
    reward += 1.5
    reason = 'Run on R&D to recharge an installed card with Padma.'
  }
  if (v.mission?.id === 'photo' && v.mission.progress[0] < goal.photo && via === 'chastushka') {
    reward += 4
    reason = 'Use sabotage to put more cards in Archives.'
  }
  if (easy && !first) reward -= 3
  if (via === 'red_team') reward += 2.9
  if (via === 'bravado') reward += 5
  reward += runBonus(x, s, via) + historicalRun(x, s, via, !!repeat, extra) + payout * (r.credits < 10 ? 1.35 : 0.65)
  if (!repeat && !drain) reward += centralBonus(x, s, via)
  if (hard && !(asset && hostile) && has(s.root, 'phat_gioan_baotixita')) reward += 8
  return { reward, reason, risk, grip, shield, atAccess, event, repeat, extra, charge, trashCost, unknown: unknown.length }
}

type Target = NonNullable<ReturnType<typeof targetValue>>

// Diviner ends the run if the random card lost to net damage has odd
// cost. The event starting this run is no longer a possible hit.
function canSurviveDiviner(v: View, via: string) {
  const played = v.phase === 'action' && cards[via]?.type === 'event'
    ? v.runner.hand.find(f => f.id === via) : undefined
  return v.runner.hand.some(f => f !== played && (spec(f)?.cost ?? 0) % 2 === 0)
}

function startBudget(x: Context, s: Server, via: string, target: PickBudget, fees?: number[]) {
  const { v } = x, r = v.runner, { event } = target
  const grip = target.grip + target.shield
  const priceToPlay =
    event && v.phase === 'action' ? Math.max(0, (cards[via].cost ?? 0) - (cardHints[via]?.access?.discountPerIce ?? 0) * s.ice.length) : 0
  const capacitor = systemReady(v, 'capacitor') && r.credits - priceToPlay <= capacitorLimit
  const funding = runFunding(v, s, via) + (capacitor ? capacitorCredits : 0)
  const companion = via === 'pinhole_threading' && x.opponent?.list ? bank(v, 'mystic_maemi') : 0
  let launch = 0, passes = 0, net = 0, launchClicks = 0
  if (event && v.phase === 'action' && has(r.discard, via)) for (const t of x.roots)
    if (t.rezzed && !t.suppressed) launch += cardHints[t.id!]?.repeatEventCost ?? 0
  for (const f of s.root) {
    if (!v.run && f.rezzed && !f.suppressed && cardHints[f.id!]?.locksRemoteUntilHQ) return
    const scaled = !v.run && f.rezzed && !f.suppressed && cardHints[f.id!]?.powerToll
    if (scaled) {
      launch += scaled.credits * counters(f, 'power')
      launchClicks += (scaled.clicks ?? 0) * counters(f, 'power')
    }
    const tax = f.rezzed && !f.suppressed && cardHints[f.id!]?.serverTax
    if (!tax) continue
    passes += (tax.perIce ?? 0) * s.ice.length
    if (!v.run) {
      launch += tax.credits ?? 0
      launchClicks += tax.clicks ?? 0
      net += tax.net ?? 0
    }
  }
  const identity = v.corp.identity
  const entryTax = !identity.suppressed && cardHints[identity.id!]?.runEntry
  if (!v.run && entryTax)
    launch += identity.face ? (remote(s) ? entryTax.remote : 0) : (s.id === 'hq' ? entryTax.hq : 0)
  if (!v.run) for (const f of v.corp.other) {
    if (f.suppressed || f.otherZone === 'removed') continue
    const rule = cardHints[f.id!]
    if (rule?.firstRunCredits && !Object.values(x.m.runs ?? {}).some(Boolean)) launch += rule.firstRunCredits
    if (!via && !x.m.basicRun) launchClicks += rule?.firstBasicRunClicks ?? 0
  }
  // Bad publicity and run credits arrive too late for an initiation fee.
  const entry = Math.max(0, priceToPlay - companion) - slipstreamIncome(v, via) + launch
  if (net && flatlineBlocked(v)) net = Math.min(net, grip)
  if ((launch && entry > r.credits) || net > grip) return
  let budget = r.credits + funding - entry + (target.charge && r.credits < 6 ? 2 : 0)
  let drained = 0, clicks = runClicks(v, via) - launchClicks
  if ((fees || launchClicks) && clicks < 0) return
  if (!v.run && v.choices?.length) {
    const fee = serverChoiceCost(x, s, Math.max(0, r.credits - entry), clicks)
    budget -= fee.credits
    drained += fee.credits
    clicks -= fee.clicks
  }
  return { budget, clicks, entry, funding, drained, cost: passes, damage: net }
}

type PickBudget = ReturnType<typeof runGrip> & { charge: boolean }

export function launchBudget(x: Context, site: Server, via: string) {
  const target = { ...runGrip(x, via), charge: false }
  if (target.event && x.v.phase === 'action') target.grip += cardHints[via]?.selfCore ?? 0
  const start = startBudget(x, site, via, target)
  return start && { ...start, grip: target.grip, event: target.event }
}

type NextLayer = {
  restore?: SubEffect
  local: number; broken: boolean; taxed?: Set<string>; used?: Record<string, number>
  trace?: { bank: number; cost: number; cash: number }
}

// A single already-rezzed layer in its real server. Keep the other ice
// in scope for strength, limited-break allocation and positional effects.
export function nextLayer(x: Context, s: Server, via: string, budget: StealBudget,
    carry: Inventory, ahead: number, taxed?: string[]) {
  const layer: NextLayer = { local: 0, broken: false, taxed: taxed && new Set(taxed) }
  const target = { ...runGrip(x, via), reward: 0, risk: 0, reason: '', repeat: false,
    extra: 0, charge: false, trashCost: 0, unknown: 0 }
  const route = estimatePassage(x, s, via, target, undefined, carry, { budget, ahead, layer })
  return route && { ...route, layer }
}

// Before making a run, walk known ice outside in with a budget of credits,
// clicks and damage capacity. Unknown ice is a risk term, never looked up.
function estimatePassage(x: Context, s: Server, via: string, target: Target, fees?: number[], carry?: Inventory,
    tail?: { budget: StealBudget; ahead: number; layer?: NextLayer }) {
  const { v, hard, easy } = x
  const { runner: r, corp: c } = v
  let grip = target.grip + target.shield
  let { reward, risk } = target
  const single = tail?.layer
  const temporary = single ? tail.budget.runCredits : 0
  const start = tail
    ? { budget: tail.budget.credits + temporary, clicks: tail.budget.clicks, entry: 0, funding: temporary, drained: 0, cost: 0, damage: 0 }
    : startBudget(x, s, via, target, fees)
  if (!start) return
  const { entry, funding } = start
  let { budget, clicks, drained, cost, damage } = start
  let earned = 0, upfront = 0, tags = 0
  const beforeIce = clicks
  const bypass = tail ? 0 : Math.min(s.ice.length, bypassCount(v, via))
  // Pay run-start damage before offering grip cards at the outer ice.
  const spendable = grip - Math.max(target.shield, damage)
  if (spendable < 0) return
  // Each possible defense spends its own copy of the remaining tools.
  const pool = carry ? {
    ...carry.pool, grip: spendable, limits: carry.pool.limits && { ...carry.pool.limits },
    tools: carry.pool.tools.map(t => ({ ...t })), usedCrew: carry.pool.usedCrew?.slice(),
  } : breakPool(x, spendable)
  let breakerBank = carry?.breakerBank ?? breakerFunds(v), successLoss = 0
  const taxed = single?.taxed ?? (x.breakers.some(b => cardHints[b.id!]?.successfulBreakLoss) ? new Set<string>() : undefined)
  if (single) single.taxed = taxed
  let usedBypass = false, pendingInstall = false
  let installable: Set<string> | undefined
  let first = (!tail || !!single) && !!cardHints[r.identity.id!]?.firstEncounterType
  const rezLimit = cardHints[via]?.maxIceRezzes ?? Infinity
  let bankAtSuccess = c.credits, traceReserve = 0
  let unknownRezzes = 0, lostClick = false, noSpend = false
  let anonymousRisk = 0, encountered = 0
  const outer = (tail?.ahead ?? s.ice.length) - 1
  for (let i = outer; i >= (single ? outer : 0); i--) {
    if (damage > grip) return
    const layer = v.run ? s.ice[i] : runStartIce(s.ice[i], via)
    if (fees && fees[i] < 0) continue
    if (fees) bankAtSuccess -= fees[i]
    const seen = layer.seenId && !layer.rezzed ? { ...layer, id: layer.seenId } : layer
    if (!single && layer.rezzed && !iceBlank(layer)) damage += cardHints[layer.id!]?.passIce?.net ?? 0
    if (!single && layer.rezzed && passTag(layer, c.credits)) tags++
    const ordinal = fees ? encountered++ : s.ice.length - i - 1
    const price = ordinal === 1 && bypass > 1 ? secondBypassClicks(via) : 0
    if (((ordinal < bypass && price <= clicks) || (via === 'spear_phishing' && i === 0)) &&
        !bypassBlocked(seen, s) && !stopsOnRez(x, seen)) {
      clicks -= price
      first = false
      continue
    }
    if (!layer.rezzed && (!rezLimit || x.m.blockOuter && i === s.ice.length - 1)) continue
    // Price at most this many anonymous ice threats. A remembered inner
    // stop still matters: the Corp can reserve its single rez for that ice.
    if (!layer.rezzed && !layer.seenId && ++unknownRezzes > rezLimit) continue
    // A prior reveal identifies this physical copy. Price its public
    // print when the Corp can rez it, without assuming live abilities.
    let ice = first ? firstEncounter(x, seen) : seen
    const bonus = lostClick && !v.run && cardHints[ice.id!]?.strengthOnClickLoss
    if (bonus && !iceBlank(ice)) ice = { ...ice, strength: baseIceStrength(v, ice, s) + bonus }
    const bankhar = hard && x.m.bankhar === s.id && i === s.ice.length - 1 - bypass
    if (!ice.rezzed && (ice.seenId || fees)) {
      const afterRez = fees ? bankAtSuccess : c.credits - iceFee(x, ice, s, true, via)
      if (afterRez < 0) continue
      if (!fees) bankAtSuccess = Math.max(0, bankAtSuccess - (c.credits - afterRez))
      if (stopsOnRez(x, ice)) return
      if (passTag(ice, afterRez)) tags++
    } else if (!ice.rezzed) {
      const available = c.credits - (via === 'tread_lightly' ? 3 : 0)
      if (available > 0) {
        if (bankhar && grip - damage < 3) return
        if (hard) {
          if (grip - damage < 3 && available >= 3 && c.hand.length && r.deck &&
              (x.opponent ? x.opponent.threat('anemone')
                : spec(c.identity)?.faction === 'jinteki' || v.servers.some(t => has(t.ice, 'anemone'))))
            risk += grip - damage < 2 ? 14 : 6
          // The starting guard on Lab R&D is a code gate. Adding a fracter
          // to this rig can't improve our chance of matching that class.
          const covered = v.turn === 1 && v.heist?.systems && v.heist.job === 'lab' && s.id === 'rd' &&
            i === 0 && x.breakers.some(f => classes[f.id!] === 'code gate')
          const share = uncoveredIceShare(x, available, undefined, s, layer, first)
          if (risksPrograms(x, s, layer, available, budget - cost, first)) risk += 4
          // Komainu can empty any size grip. A live Knives counter
          // then kills in the same run, even if Faust breaks every row.
          const komainu = x.opponent?.list?.reboot_komainu ? 'reboot_komainu' : 'komainu'
          if (x.opponent?.list?.[komainu] && x.opponent.possible(komainu) &&
              c.scored.some(t => t.id === 'house_of_knives' && !t.suppressed && counters(t, 'agenda') &&
                !t.runLimits?.[0]?.used)) {
            const possible = { ...layer, id: komainu }
            const wall = first ? firstEncounter(x, possible) : possible
            if (iceFee(x, wall, s) <= available) {
              const quote = planBreak(x, wall, s, via, pool)
              if (quote.cost > budget - cost || quote.grip >= grip - damage) risk += 15
            }
          }
          const missing = share !== undefined ? 3 * share
            : covered || has(v.rig, 'mayfly') ? 0 : Math.max(0, 3 - x.breakers.length)
          const reserve = missing * (remote(s) ? 0.9 : 0.36)
          const poor = budget - cost < 4 ? remote(s) ? 2 : 0.7 : 0
          risk += 0.25 + reserve
          risk += poor
          anonymousRisk += reserve + poor
        } else risk += x.breakers.length >= 2 ? 0.4 : 0.9
        if (available >= 4 && grip < 2) risk += 3
      }
      if (available >= 0) first = false
      if (via === 'tread_lightly' && c.credits > 0) reward += 0.65
      continue
    }
    first = false
    // Femme bypasses the encounter ability as well as the rows.
    const femme = markedBypassCost(x, ice, s)
    if (femme <= budget - cost && femme <= planBreak(x, ice, s, via, pool).cost + encounterFee(ice)) {
      cost += femme
      continue
    }
    if (hard && forcedPsiLoss(x, s, ice, budget - cost, bankAtSuccess, grip - damage, clicks, via)) return
    cost += encounterFee(ice)
    const hit = advancedDamage(ice)
    if (hit) {
      damage += hit
      pool.grip = Math.max(0, grip - Math.max(target.shield, damage))
    }
    if (ice.id === 'ip_block' && !iceBlank(ice) && x.breakers.some(b => spec(b).subtypes.includes('ai'))) tags++
    const before = poolDrain(encounterDrain(ice), budget - funding, funding, cost)
    budget -= before
    drained += before
    const tagCost = tags && (ice.id === 'f2p' || cardHints[ice.id!]?.endOrTagCost || cardHints[ice.id!]?.stopPerTagAtThreat !== undefined)
    const noClicks = !clicks && r.clicks && cardHints[ice.id!]?.clickLossOnly
    const encounter = tagCost || noClicks
      ? { ...x, v: { ...x.v, runner: { ...x.v.runner, clicks, tags: (r.tags ?? 0) + tags } } } : x
    const quote = planBreak(encounter, ice, s, via, pool)
    // Restricted credits cannot pay an ice's own toll or be carried
    // through to the steal. A delayed loss happens only after access.
    const payment = noSpend ? undefined : fundBreak(encounter, ice, s, via, quote.cost, breakerBank, taxed)
    const payable = payment?.pool ?? quote.cost
    let passage = payable, drain = 0
    const early = poolDrain(breakReserve(x, ice, s, via, quote), budget - funding, funding, cost)
    if (early && passage + early > budget - cost) passage = Infinity
    if (bankhar && passage > budget - cost) {
      const hits = iceEffects(ice, s, encounter.v).length
      if (grip - damage < hits) return
      damage += hits
      risk += hits * 1.25
      passage = 0
    } else if (ice.id === 'bran_1_0' && !iceBlank(ice) && clicks >= 2 && passage > 5 && !easy &&
        !iceEffects(ice, s, v).some(fx => fx?.installFrom && installDanger(x, s, fx))) {
      clicks -= 2
      risk += 2.2
      passage = 0
    } else if (hard && ice.id === 'karuna' && !Number.isFinite(passage) && grip - damage >= 4) {
      damage += 4
      passage = 0
      risk += 4
    } else if (ice.id === 'whitespace') {
      const loss = whitespaceLoss(budget - Math.max(funding, cost))
      if (loss < passage) {
        passage = 0
        drain = loss
      }
    } else if (ice.id === 'tithe' && passage > budget - cost) {
      damage++
      passage = 0
      risk += 1
    } else if (ice.id === 'diviner' && !Number.isFinite(passage) && grip - damage >= 3 &&
        (target.shield > damage || canSurviveDiviner(v, via))) {
      damage++
      passage = 0
      risk += 2
    } else if (ice.id === 'funhouse') {
      if (!easy && v.mission?.id === 'fraud' && v.mission.progress[0] === goal.fraud - 1) return
      passage = Math.min(passage, 2)
      risk += 1
    }
    if (damage > grip) return
    const click = !i ? clickSteal(encounter, s, ice, via, clicks, budget - cost, passage, grip - damage) :
      !tail && clickRoute(encounter, s, ice, via, clicks, budget - cost, passage, grip - damage, { pool, breakerBank })
    if (click) {
      clicks -= click
      risk += click * 1.2
      passage = 0
    } else if (!Number.isFinite(passage) || passage > budget - cost) {
      const alternative = openIce(encounter, ice, s, clicks, budget - cost, pool, bankAtSuccess - traceReserve)
      if (!alternative) {
        // Reserve one limited bypass for a layer the rig can't pass.
        if (single || usedBypass || !opensRoute(x, ice, s)) return
        usedBypass = true
        if (decoderPassTag(ice)) tags++
        risk += 4
        continue
      }
      // Don't carry an unspecified new breaker or a missing rig into
      // a second run. A fully projected reactive install is reusable.
      if (single && (alternative.install || alternative.removed || alternative.fetched?.removal ||
          pool.usedHost && !carry?.pool.usedHost || iceEffects(ice, s, v).some(fx => fx?.returnToGrip))) return
      if (single && alternative.installRisk) {
        if (!alternative.restore || !alternative.installable?.size) return
        single.restore = alternative.restore
      }
      if ((alternative.installRisk ?? 0) >= installThreat.possible) {
        pendingInstall = true
        if (alternative.installable?.size) {
          if (!installable) installable = alternative.installable
          else for (const id of alternative.installable) installable.add(id)
        }
        risk += alternative.installRisk === installThreat.visible ? 4 : 1
      }
      passage = alternative.cost
      traceReserve += alternative.traceReserve ?? 0
      if (single && alternative.traceBank !== undefined)
        single.trace = { bank: alternative.traceBank, cost: passage,
          cash: Math.max(0, cost + passage - funding) }
      if (alternative.fetched) x = afterInstall(x, alternative.fetched)
      noSpend ||= !!alternative.noSpend
      drain = alternative.drain ?? 0
      spend(pool, alternative.used)
      if (single) single.used = alternative.used
      risk += alternative.risk
      clicks -= alternative.clicks
      if (alternative.clicks && s.root.some(f => f.rezzed && !f.suppressed && cardHints[f.id!]?.emptyPoolOnRunClick))
        drain = Infinity
      if (alternative.clicks && (cardHints[ice.id!]?.loseClickOrEnd || cardHints[ice.id!]?.endOrTag))
        lostClick = true
      const toll = alternative.damageToll ?? 0
      damage += alternative.damage - toll
      if (toll) {
        grip -= toll
        const shield = Math.max(0, target.shield - damage)
        const cash = budget - Math.max(funding, cost + passage)
        if (!canPayDamageToll(x, s, via, grip - damage - shield, shield, i > 0, { clicks, credits: cash })) return
      }
      tags += alternative.tags ?? 0
    } else if (passage === payable) {
      if (single) { single.broken = true; single.used = quote.used }
      if (payment) {
        if (single) single.local = quote.cost - payment.pool - payment.used
        breakerBank -= payment.used
        taxed?.add(payment.uid)
        successLoss += payment.loss
      }
      drain = breakDrain(ice, s)
      spend(pool, quote.used, quote.grip)
      grip -= quote.grip
      // Cards paid to Faust cost draw actions and cannot absorb
      // damage during access, even though they cost no credits.
      if (quote.grip && (cardHints[ice.id!]?.gripPerBreak || x.breakers.some(f => baseDesign(f.id!) === 'faust')))
        risk += 0.65 * quote.grip
    }
    // Damage prevention cannot pay a breaker’s grip cost.
    pool.grip = Math.max(0, grip - Math.max(target.shield, damage))
    if (!iceBlank(ice) && cardHints[ice.id!]?.runTag === 'encounter') tags++
    if (decoderPassTag(ice) && !fundedDecoder(x, ice, s, via, budget - cost)) tags++
    cost += passage
    const after = poolDrain(drain, budget - funding, funding, cost)
    budget -= after
    drained += after
    // A remaining reward can pay for the next layer or the steal,
    // but the Runner must first afford this layer without it.
    if (passage === payable && cost <= budget && !noSpend && !bankhar && ice.rezzed &&
        icePreview[ice.id!]?.subs.some(fx => fx.runnerGain)) {
      for (const fx of iceEffects(ice, s, encounter.v)) if (fx?.safeToFire && fx.runnerGain) {
        upfront = Math.max(upfront, entry + drained + Math.max(0, cost - funding) - earned)
        earned += fx.runnerGain
        budget += fx.runnerGain
      }
    }
    if (noSpend) budget = Math.min(budget, cost)
    while (!single && i && passage === payable) {
      const swap = inwardSwap(x, ice, s.ice[i - 1], s, via, pool)
      if (swap === undefined || cost + swap > budget) break
      cost += swap
      i--
    }
  }
  if (!single) for (const f of s.root) {
    const fee = cardHints[f.id!]?.approachToll
    if (!fee || f.suppressed) continue
    const remaining = Math.max(0, funding - cost)
    if (clicks < fee.clicks || (x.opponent?.list && payToll(x, s, fee, clicks, budget - cost - remaining, remaining)))
      cost += fee.credits
    else {
      if (x.opponent?.list) clicks -= fee.clicks
      risk += 1.5
    }
  }
  if (!single) for (const f of successSite(v, s, via).root) {
    if (f.rezzed && !f.suppressed) damage += (cardHints[f.id!]?.successNet ?? 0) +
      (clicks === 0 ? cardHints[f.id!]?.lastClickCore ?? 0 : 0)
  }
  if (
    v.mission?.id === 'license' &&
    s.ice.some((t) => !t.rezzed || t.id === 'funhouse') &&
    grip < 4 &&
    (clicks < 1 || budget - cost < 2)
  )
    risk += 13
  if (damage > grip && flatlineBlocked(v)) damage = grip
  if (cost > budget || damage > grip) return
  // Karunā can be passed by taking four net damage. Jinteki's next
  // turn can start with Reaper Function or Bladderwort. Allow time to
  // draw after paying that damage when this is only the Archives probe.
  if (hard && v.heist?.job === 'warehouse' && s.id === 'archives' && !v.heist.progress &&
      damage && spec(c.identity)?.faction === 'jinteki' && r.deck && grip - damage + clicks < 2)
    return
  const spent = entry + drained + Math.max(0, cost - funding) - earned
  const rebate = clickIncome(v, beforeIce - clicks)
  // A trace we've paid through can't leave the same credits available
  // for a transfer on success. The reserve nets out prior ice income.
  bankAtSuccess = Math.max(0, bankAtSuccess - traceReserve)
  return { pool, breakerBank, after: x, spent, upfront, successLoss, bankAtSuccess, cost, clicks, damage, rebate, tags, grip: grip - target.shield, reward, risk, noSpend, anonymousRisk, pendingInstall, installable,
    runCredits: noSpend && !single ? 0 : Math.max(0, funding - cost) }
}

export type Inventory = { pool: BreakPool; breakerBank: number; gainedClick?: boolean }

// Compare the two ways of paying for this stop through the same inner
// ice. Resume after the current layer so launch costs, funding and
// first-encounter bonuses cannot be used again. Never fork recursively.
export function clickRoute(x: Context, site: Server, ice: Face, via: string, clicks: number,
    cash: number, price: number, hand = x.v.runner.hand.length, carry?: Inventory): number {
  const ahead = site.ice.findIndex(t => t.uid === ice.uid)
  if (ahead < 0) return 0
  if (!ahead) return clickSteal(x, site, ice, via, clicks, cash, price, hand)
  return clickSteal(x, site, ice, via, clicks, cash, price, hand, budget => {
    if (site.ice.some((t, i) => i < ahead && !t.rezzed)) return
    const target = { grip: hand, shield: 0, atAccess: hand, event: false, reward: 0, risk: 0,
      reason: '', repeat: false, extra: 0, charge: false, trashCost: 0, unknown: 0 }
    const path = estimatePassage(x, site, via, target, undefined, carry, { ahead, budget })
    if (!path || path.pendingInstall || path.noSpend || path.clicks < 0) return
    return { ...budget, clicks: path.clicks, credits: budget.credits - path.spent, hand: path.grip - path.damage }
  })
}

export function afterSuccess(x: Context, s: Server, target: { shield: number; grip: number; atAccess: number },
    route: { damage: number; grip: number; clicks: number }) {
  const { v, hard } = x
  const { runner: r } = v
  const { grip, damage } = route
  const step = centralStep(x, s)
  const clicks = route.clicks + Number(step === 3)
  const successDamage = hard && !x.m.success
    ? v.servers.reduce((sum, other) => sum + (other.id === s.id ? 0 :
        other.root.filter(f => f.id === 'sacrifice_zone_expansion' && counters(f) > 0).length), 0)
    : 0
  // This meat damage can fire before any access. Net shields cannot pay it.
  if (successDamage > grip - Math.max(0, damage - target.shield)) return
  const cycleDamage = Number(step === 3)
  if (cycleDamage && grip + target.shield < damage + successDamage + cycleDamage) return
  const buffer = target.atAccess - (target.grip - grip) - damage - successDamage - cycleDamage +
    Number(step === 2 && r.deck > 0 && availableDraws(x) > 0)
  return { clicks, buffer, successDamage }
}

export function routeOdds(x: Context, site: Server, via = '', limit = 8,
    options?: Assessment & { carry?: Inventory }): RouteOdds | undefined {
  x = bindRun(x, site, via)
  const target = { ...runGrip(x, via), reward: 0, risk: 0, reason: '', repeat: false,
    extra: 0, charge: false, trashCost: 0, unknown: 0 }
  const { runner: r, corp: c } = x.v
  const income = historicalIncome(x, successSite(x.v, site, via)) + (cardHints[via]?.runIncome?.success ?? 0)
  const accessFee = remote(site) && !c.identity.suppressed ? cardHints[c.identity.id!]?.remoteAccessCost ?? 0 : 0
  return jointOdds(x, site, via, limit, (s, fees) => {
    const path = estimatePassage(x, s, via, target, fees, options?.carry)
    if (!path || path.pendingInstall || r.credits < path.spent || path.clicks < 0) return
    const arrival = afterSuccess(x, successSite(x.v, s, via), target, path)
    if (!arrival) return
    const cash = r.credits - path.spent + income
    const locked = path.noSpend ? cash : 0
    const credits = cash - locked - Math.max(0, accessFee - path.runCredits)
    if (credits < 0) return
    const budget = {
      hand: arrival.buffer, clicks: arrival.clicks, credits,
      runCredits: Math.max(0, path.runCredits - accessFee), afterRun: 0,
    }
    return { budget, spent: Math.max(path.upfront, path.spent), locked, bank: path.bankAtSuccess,
      temporary: path.runCredits, after: path.after, noSpend: path.noSpend }
  }, options)
}

// Information gained on one breach can change the target of the
// next run. Spent tools stay spent and unused run credits expire.
export function followupReach(x: Context, site: Server, after: StealBudget, carry?: Inventory) {
  if (after.clicks < 1) return 0
  const { v } = x, r = v.runner
  const runner = { ...r, clicks: after.clicks, credits: after.credits + after.afterRun,
    hand: r.hand.slice(0, Math.max(0, after.hand)) }
  // A live breach already includes the strength bonus on the breaker's
  // face. Repeating that assignment is legal. A projected route can choose again.
  const runBoost = v.run ? null : undefined
  const next: Context = { ...x, runBoost, m: { ...x.m, success: true, runCard: undefined },
    v: { ...v, runner, phase: 'action', successfulRun: true, run: undefined, runSource: undefined } }
  return routeOdds(next, site, '', 8, { carry })?.steal ?? 0
}

export function run(x: Context, s: Server, via = ''): Plan {
  if (repeatsStop(x, s, via)) return skip
  x = bindRun(x, s, via)
  if (!cardHints[via]?.breachDrain) return runOutcome(x, s, via, false)
  // Price alternatives in the same projected world. Eater can earn
  // the transfer, but it can't also deliver a winning access.
  const breakers = x.breakers.filter(f => !cardHints[f.id!]?.blocksAccessOnBreak)
  const access = runOutcome(breakers.length === x.breakers.length ? x : { ...x, breakers }, s, via, false)
  const payment = runOutcome(x, s, via, true)
  return payment.score > access.score ? payment : access
}

function runOutcome(x: Context, s: Server, via: string, drain: boolean): Plan {
  const target = targetValue(x, s, via, drain)
  if (!target) return skip
  const success = successSite(x.v, s, via)
  if (!drain && s.ice.some(f => !f.rezzed) && s.ice.every(f => f.rezzed || f.seenId) &&
      (hasRootRezzes(success) || success.root.some(f => f.rezzed && cardHints[f.id!]?.restrictAccessTrace !== undefined))) {
    let worst: Plan | undefined
    for (const fees of defenses(x, s, via, true)) {
      const reply = ratePassage(x, s, via, drain, target, fees)
      if (!worst || reply.score < worst.score) worst = reply
    }
    return worst ?? skip
  }
  return ratePassage(x, s, via, drain, target)
}

function ratePassage(x: Context, entry: Server, via: string, drain: boolean, target: Target, fees?: number[]) {
  const route = estimatePassage(x, entry, via, target, fees)
  if (!route) return skip
  const s = successSite(x.v, entry, via)
  if (drain || cardHints[via]?.skipsCentralAccess || cardHints[via]?.replaceBreach ||
      !hasRootRezzes(s) && !route.installable)
    return rateArrival(x, s, via, drain, route, target)
  // Compare entire replies. The strongest credit tax and the largest
  // trace boost often cannot both be paid by the defending Corp.
  const sites = [s]
  if (route.installable) for (const id of route.installable) {
    const guard = { id, uid: '?install' }
    if (hasRootRezzes({ ...s, root: [guard] })) sites.push({ ...s, root: [...s.root, guard] })
  }
  let worst: Plan | undefined
  for (const board of sites) {
    const replies = rootRezzes(x, board, route.bankAtSuccess)
    if (!replies) return skip
    for (const { site, bank } of replies) {
      if (board !== s && !site.root[site.root.length - 1].rezzed) continue
      const v = route.after.v
      const after = site === s ? route.after : projectRun(route.after, { ...v,
        corp: { ...v.corp, credits: bank }, servers: v.servers.map(t => t.id === s.id ? site : t) })
      const current = rateArrival(x, s, via, drain, { ...route, bankAtSuccess: bank, after }, target, site)
      if (!worst || current.score < worst.score) worst = current
    }
  }
  return worst ?? skip
}

function rateArrival(x: Context, s: Server, via: string, drain: boolean,
    route: NonNullable<ReturnType<typeof estimatePassage>>, target: Target, priced = s): Plan {
  // A tag gained on the way in can pay for a stop *before* access,
  // every time we try. Clearing it after the run cannot help. The
  // Runner can still attack the source itself or use a safer route.
  if (x.skirmish && route.tags && x.roots.some(f => f.rezzed && !f.suppressed &&
      !s.root.includes(f) && cardHints[f.id!]?.spendTagToStopOtherServer)) return skip
  const { v, hard, easy } = x
  const { runner: r, corp: c } = v
  const { repeat, extra, unknown } = target
  const { spent, cost, damage, grip } = route
  const arrival = afterSuccess(x, s, target, route)
  if (!arrival) return skip
  const { clicks, buffer, successDamage } = arrival
  let { reward, risk } = route
  if ((r.tags || route.tags) && x.breakers.length &&
      s.root.some(f => f.rezzed && !f.suppressed && cardHints[f.id!]?.spendTagToTrashProgram)) risk += 6
  reward += route.rebate * (r.credits < 8 ? 1 : 0.5)
  let reason = target.reason
  // Account for income and draw on success. With clicks left there is
  // usually time to rebuild the grip or take credits after the run.
  let income = historicalIncome(x, s) + (via === 'red_team' ? 3 : cardHints[via]?.runIncome?.success ?? 0)
  if (hard && v.heist?.job === 'hq' && v.heist.systems) {
    const breach = systemRun(x, s, via, extra, clicks)
    income += breach.income
    reward += breach.bonus
    reason = breach.reason ?? reason
    if ((s.id === 'hq' || s.id === 'rd') &&
        magistrateCost(x) > r.credits - spent + income + route.runCredits)
      risk += 5
    // Against Paywall an advanced remote might hold Bellona. Don't spend
    // the last of the steal budget getting there if we have time to fund it.
    if (v.heist.plan === 'paywall' && unknown && remote(s) && s.root.some(f => !f.id && counters(f) >= 2) &&
        r.credits - spent + income + route.runCredits < 5 + magistrateCost(x) && clicks > 0)
      risk += 10
  }
  // All pilots account for Bangun's printed damage. Operator also plans
  // for that faceup agenda outside Skirmish.
  const bangun = facingBangun(v)
  const installed = (usesAccessHistory(x) || (!easy && bangun)) && remote(s) &&
    !cardHints[via]?.skipsCentralAccess && s.root.find(isAgenda)
  const accessFee = remote(s) && s.root.length && !c.identity.suppressed &&
    !cardHints[via]?.skipsCentralAccess ? cardHints[c.identity.id!]?.remoteAccessCost ?? 0 : 0
  // A run-long payment lock leaves money in the bank but disables
  // all credit sources through the breach, including success income.
  const locked = route.noSpend ? r.credits - spent + income : 0
  const cash = r.credits - spent + income - locked
  for (const f of s.root) {
    const hit = f.rezzed && !f.suppressed && cardHints[f.id!]?.destroyRoomTrace
    if (!hit || flatlineBlocked(v)) continue
    // This trace fires before the income and draws from success.
    const need = traceBoostNeeded(v, s.root.length + s.ice.length - 1)
    if (hit > grip + target.shield - damage && need - spent + route.runCredits <= c.credits) return skip
  }
  const lost = Math.min(route.successLoss, Math.max(0, cash))
  risk += lost * 0.6
  const net = (value: number, tax: number) => {
    const stop = v.phase === 'action' && target.event && !bypassCount(v, via)
      ? eventStopRisk(x, s, via, r.credits - (cards[via]?.cost ?? 0) + route.runCredits) : 0
    return value - Math.max(0, value) * stop * stop - tax
  }
  if (drain) {
    const payoff = drainPayoff(x, via, route.bankAtSuccess, buffer - target.shield, clicks)
    if (payoff === skip) return skip
    return { ...payoff, score: net(reward + payoff.score - risk, spent * (hard ? 0.58 : 0.36)) }
  }
  if (accessFee && accessFee > cash + route.runCredits) return skip
  const budget = {
    hand: buffer, clicks, credits: cash - Math.max(0, accessFee - route.runCredits),
    runCredits: Math.max(0, route.runCredits - accessFee),
    afterRun: locked + afterRunIncome(via, s, 1 + extra) + route.rebate - lost,
  }
  let removal: Plan | undefined
  if ((priced.root.length || route.installable) && !cardHints[via]?.skipsCentralAccess && !cardHints[via]?.replaceBreach) {
    const profit = income + route.rebate + afterRunIncome(via, s, 0) - spent - lost
    const defense = defendedBreach(route.after, priced, budget, route, profit, risk)
    removal = defense.removal
    if (!defense.budget) return removal ?? skip
    budget.credits = defense.budget.credits
    budget.runCredits = defense.budget.runCredits
  }
  const pinhole = via === 'pinhole_threading' && !!x.opponent?.list
  if (pinhole) {
    const target = pinholeTarget(x, s, budget)
    if (!target) return skip
    reward += target.score + (sweep(x, s, via, target.fee)?.score ?? 0)
    if (has(s.root, 'adrian_seis')) risk += 4
    reason = 'Use a cheaper entrance to remove a protected card in another server.'
  }
  const tags = x.opponent?.list && cardHints[via]?.alternateAccess?.tags
  if (tags && clicksToClear((r.tags ?? 0) + tags, budget.credits) > clicks) {
    if (buffer + Math.min(clicks, r.deck) < tagDamage(x, (r.tags ?? 0) + tags)) return skip
    if (x.opponent?.tagPlan) risk += 3
  }
  const known = x.opponent?.list && !cardHints[via]?.bottomAccess && centralPrizes(x, priced, via, budget)
  const blindAccess = x.opponent?.list && (remote(s) ? unknown > 0 :
    !cardHints[via]?.skipsCentralAccess &&
    (s.id !== 'archives' || !!cardHints[via]?.alternateAccess || c.discard.some(f => !f.id)))
  let window: Plan['window']
  if (x.opponent?.list) {
    const available = budget.credits + budget.runCredits
    if (remote(s) && unknown && !pinhole && !cardHints[via]?.skipsCentralAccess) {
      let reach: Map<string, number> | undefined
      if (hard && !installed && !cardHints[via]?.alternateAccess) {
        if (s.ice.some(f => !f.rezzed) && scoreWindow(x, s).points >= 0.35) {
          const odds = routeOdds(x, s, via, 8, { byAgenda: true })
          if (odds) {
            reach = odds.agendaReach
            risk -= route.anonymousRisk
            // A failed probe can still disclose ice and cost the Corp money.
            risk += 0.66 * (1 - odds.breach) * Math.max(7, target.reward)
          }
        }
        const bid = contest(x, priced, budget, 1, reach)
        reward += bid.value
        window = bid.window
      }
      reward += 6 * fundedSteals(x, priced, budget, reach)
      const denial = scoreDenial(x, s, available + trashCredits(v))
      if (denial) reward += denial * (1 - scoreWindow(x, s).agenda)
    }
    // Every agenda has this fee, even before its identity is known.
    // Keep income, replacement breaches and runs with other payoffs live.
    if (blindAccess && !known && !installed && !income && budget.afterRun === locked && available < stealFee(x, 0, priced))
      risk += 5
    if (remote(s) && s.ice.every(f => f.rezzed) && s.root.length === 1 && s.root[0].id === 'magistrate_revontulet' &&
        s.root[0].rezzed && !s.root[0].suppressed && available >= target.trashCost &&
        !cardHints[via]?.skipsCentralAccess && via !== 'pinhole_threading') {
      reward = Math.max(reward, 8)
      reason = 'Remove the extra cost of stealing on every server.'
    }
  }
  const asset = remote(s) && !cardHints[via]?.skipsCentralAccess
    ? s.root.find(f => !f.suppressed && cardHints[f.id!]?.pointsOnAccessTrash) : undefined
  const assetPoints = asset && trashPoints(x, asset)
  const assetPrize = asset && assetPoints && budget.credits + budget.runCredits >=
    Math.max(target.trashCost, trashPrice(x, asset, priced) - trashCredits(v, asset))
    ? { ...plan(assetPoints >= r.goal - r.points ? 100 : 15, 'Add an agenda to your score area'), prize: assetPoints }
    : undefined
  const steal = pinhole ? undefined : installed ? exposedAgenda(x, priced, installed, budget)
    : assetPrize || known || (usesAccessHistory(x) && !via && s.id === 'archives' ? winningArchives(x, priced, c.discard, budget) : undefined)
  const beforeSteal = x.roots.reduce((n, t) => n +
    (t.rezzed && !t.suppressed ? cardHints[t.id!]?.scoreOnAgendaAccess ?? 0 : 0), 0)
  if (beforeSteal && c.points + beforeSteal >= c.goal && !pinhole) {
    if (s.root.some(t => t.rezzed && !t.suppressed && cardHints[t.id!]?.scoreOnAgendaAccess)) {
      reward += 22
      reason = 'Trash this asset before the Corp can use it against you.'
    } else if (installed || known && known.prize || blindAccess) return skip
  }
  if (!pinhole && installed && (via === 'pinhole_threading' || !steal)) return removal ?? skip
  if (x.opponent?.list && !steal?.prize && (coreCost(via) || s.ice.length)) {
    const scores = scoreExposure(x)
    const core = v.phase === 'action' ? coreCost(via) : 0
    if (core && scores.limit >= scores.future && scores.limit - core < scores.future) risk += 14
    if (scores.future && scores.limit >= scores.future) {
      const layers = s.ice.length - bypassCount(v, via)
      const rez = c.credits - (v.phase === 'action' ? cardHints[via]?.iceRezModifier?.amount ?? 0 : 0)
      if (s.ice.some((f, i) => i < layers && !f.rezzed) &&
          risksHandLimit(x, s, scores.limit - scores.future, rez, r.credits - spent + route.runCredits))
        risk += 12
    }
  }
  if (steal?.prize !== undefined) {
    reward += steal.score
    reason = steal.reason
  } else {
    if (steal) reward += steal.score
    const left = (x.opponent?.list ? buffer : grip - damage) + Number(via === 'jailbreak')
    if (!clicks && responseRisk(x, left, budget.credits)) risk += 5
    if (x.opponent?.list) {
      const bank = budget.credits + budget.afterRun
      if (!canRecover(x, left, bank, clicks)) risk += 3
      else if (blindAccess) {
        const level = possibleStealThreat(x)
        if (level > threat(v) && !canRecover(x, left, bank, clicks, r.deck, level))
          risk += remote(s) ? 10 : 2
      }
    }
    // A tag left by unbroken ice can make the very next operation
    // lethal. A visible winning steal still ends the game first.
    const exposed = (r.tags ?? 0) + route.tags
    if (x.opponent?.list && exposed && clicksToClear(exposed, budget.credits + budget.afterRun) > clicks &&
        Math.min(r.handSize, left + Math.min(clicks, r.deck)) < tagDamage(x, exposed)) risk += 11
  }
  // The run can still pay income, complete an objective or reach
  // another root. Price a known, survivable hit in lost cards.
  if (remote(s) && !pinhole && !cardHints[via]?.skipsCentralAccess) {
    const hit = s.root.reduce((n, f) =>
      n + (f.id && spec(f).type !== 'agenda' ? accessDamage(x, f.id, f) : 0), 0)
    risk += Math.max(0, Math.min(hit, buffer) - Math.max(0, target.shield - damage))
  }
  if (!pinhole && (hard || bangun) && buffer < ambushBuffer(x, s, budget)) {
    const win = hard && window?.wins ? decisiveContest(x, s, budget) : 0
    if (win <= 0.5) return skip
    // Still favor drawing up first. Don't accept a likely loss on
    // points merely because a different card would be lethal.
    risk += 20 * (1 - win)
  }
  if (hard && (!steal || (s.id === 'hq' && !steal.prize))) {
    const danger = centralRisk(x, s, grip - damage - successDamage, via, budget)
    if (danger) risk += danger === 'steal' ? 13 : 2
  }
  if (!easy && damage && remote(s) && unknown && buffer < 2) risk += 6
  // Preserve the bank for contesting a scoring window. Another central
  // access is rarely worth rebuilding several clicks' worth of credits.
  // A basic run on a lone income asset needs enough money left to trash
  // it. Run events can still pay off without buying the trash.
  const trash = Math.max(0, (target.trashCost ?? 0) - route.runCredits)
  if (trash > budget.credits && trash && (!via || cardHints[s.root[0]?.id ?? '']?.localScoreDiscount)) return skip
  // Don't buy repeated looks at the same known asset when the
  // access decision would leave it in place. Independent run rewards
  // still count, and a discounted or free trash can make it worthwhile.
  if (x.opponent?.list && trash && remote(s) && !steal && !pinhole && s.root.length === 1) {
    const f = s.root[0]
    if (f.id && cards[f.id].type === 'asset' && !remoteDenial(x, s, f)) {
      const value = valuable(f.id, true)
      if (paidTrash(x, value + damageEngine(s, f), trash, budget.credits) < leaveValue)
        reward -= value * (x.runnerStyle().trash ? 0.95 : 0.75)
    }
  }
  // A paid trash also denies the Corp a card and its future income.
  const tax = (spent + (cash - budget.credits) + (v.heist ? trash : trash * 0.15)) * (hard ? 0.58 : 0.36)
  // Even an empty Archives can pay for the next attack. Compare net
  // income to a basic credit click when no ice threatens the payout.
  if (hard && income && !cost && s.id === 'archives' && !s.ice.length && r.credits < 7 && reward < 5.8 + tax) {
    reward = 5.8 + tax
    if (!systemReady(v, 'express')) reason = 'Earn credits on open Archives to fund your next attack.'
  }
  if (via === 'overclock' && cost === 0 && s.ice.some((f) => !f.rezzed) && x.breakers.length) reward += 0.55
  // Conduit makes a repeat breach reach one card deeper and grows the
  // next turn's threat. Exploit a cheap route before the Corp can purge.
  if (hard && via === 'conduit' && extra < c.deck && cost < (repeat ? 6 : 3)) {
    reward += repeat ? Math.min(3, 6 - cost) : 3 - cost
    reason = 'Run through Conduit to dig deeper into R&D before the Corp can purge.'
  }
  // Spend more of the bank on fresh accesses in a close race. The run
  // must still be affordable and the usual damage checks still apply.
  if (!known && !repeat && !remote(s)) {
    const hint = cardHints[via], pile = hint?.alternateAccess?.breach ?? s.id
    // A random HQ access samples the whole hand. R&D instead starts
    // at the surviving prefix, even after the mandatory draw. Price
    // only the blind part of the breach. Fixed prizes are priced above.
    const seen = pile === 'hq' ? x.opponent?.held : pile === 'rd' ? x.rd : undefined
    let freshness = 1
    if (seen?.length && !hint?.bottomAccess && !hint?.skipsCentralAccess && !hint?.matchCostLimit) {
      const width = accessWidth(x, s, via, budget)
      const size = pile === 'hq' ? c.hand.length : Math.min(c.deck, width)
      const misses = seen.slice(0, size).filter(id => id && cards[id]?.type !== 'agenda').length
      const stale = misses / Math.max(1, size)
      // The first fresh card is worth more than each additional one.
      // A random HQ breach samples without replacement. R&D either
      // reaches past the retained misses or doesn't.
      let allMiss = stale
      if (pile === 'hq') {
        for (let i = 1; i < Math.min(size, width) && allMiss; i++)
          allMiss *= (misses - i) / (size - i)
      } else allMiss = Number(stale === 1)
      freshness = 1 - allMiss
      reward -= (3.65 - 1.45) * allMiss + 1.45 * (1 + Math.min(3, extra)) * stale
    }
    if (x.opponent?.list && (pile === 'rd' || pile === 'hq') &&
        !v.servers.some(t => remote(t) && t.root.some(f => !f.id && !x.m.checked?.includes(f.uid))) &&
        !responseRisk(x, budget.hand, budget.credits + budget.afterRun) &&
        canTakePoints(x, x.server(pile)!, budget) &&
        !hint?.skipsCentralAccess && !hint?.matchCostLimit && via !== 'maintenance_access') {
      // Allow time for setup, then contest the mandatory draw before
      // passing the turn. HQ can wait, R&D's top usually cannot.
      const width = Math.min(accessWidth(x, s, via, budget), pile === 'rd' ? c.deck : c.hand.length)
      const investment = Math.max(0, spent - income) + Math.max(0, r.clicks - clicks - 1)
      if (width) {
        const timed = pile === 'rd' && !hint?.bottomAccess
        const upgrade = width === 1 && v.actions.some(a => a.kind === 'play' && a.id &&
          cards[a.id].type !== 'event' && cardHints[a.id]?.access?.server === pile &&
          r.credits - (a.installCost ?? a.creditCost ?? 0) >= 3)
        const urgency = upgrade ? 0 : timed ? 0.5 + 1.5 / Math.max(1, r.clicks) : 0.45
        const uncertain = !via && s.ice.some(f => !f.rezzed && !f.seenId)
        const stop = uncertain ? uncoveredIceShare(x, c.credits, undefined, s) ?? 0 : 0
        reward += freshness * (1 - stop * stop) * Math.max(0, urgency - investment / width)
      }
    }
    // Fast advancement can take an agenda straight from HQ or from
    // the mandatory draw. Only the top card of R&D is due, even on
    // a deeper breach. Known prizes have already been valued.
    if (hard && blindAccess && !hint?.matchCostLimit && !hint?.bottomAccess &&
        via !== 'maintenance_access' && !responseRisk(x, budget.hand, budget.credits + budget.afterRun)) {
      const cards = pile === 'hq' && c.hand.length
        ? Math.min(accessWidth(x, s, via, budget), c.hand.length) *
          (1 - (x.opponent?.held?.length ?? 0) / c.hand.length)
        : Number(pile === 'rd' && c.deck > 0 && !x.rd?.[0])
      if (cards > 0) {
        const bid = contest(x, x.server(pile)!, budget, cards)
        reward += bid.value
        window = bid.window
      }
    }
    // If setup isn't an option, a wider breach can buy several fresh
    // attempts at a steal for the same trip. Give fresh extra accesses
    // close to the value of the first, provided a steal is payable.
    // Retain this incentive at the event's server choice, after the
    // card and its cost leave the hand but before the run starts.
    if (blindAccess && extra && !Object.values(x.m.runs ?? {}).some(Boolean) &&
        v.rig.some(f => !f.facedown && !f.suppressed && runnerTraits.runFirst.has(f.id!)) &&
        canTakePoints(x, x.server(pile)!, budget))
      reward += 2 * Math.min(3, extra) * freshness
  }
  if (!remote(s) && (r.goal - r.points <= 3 || c.goal - c.points <= 3)) {
    const atAccess = (b: StealBudget, site = priced) => {
      const quote: Context = site === s ? x : { ...x, server: id => id === site.id ? site : x.server(id) }
      let value = known || repeat ? 0 : closingValue(quote, s, via, b, tax)
      if (blindAccess && !steal?.prize && via !== 'maintenance_access') {
        if (hard) value += 40 * raceChance(quote, s, via, b)
        if ((cardHints[via]?.alternateAccess?.breach ?? s.id) === 'hq')
          value += 24 * Math.max(0, hqDensity(quote, b) - 0.25)
      }
      return value
    }
    let pressure = atAccess(budget)
    if (pressure && s.ice.some(f => !f.rezzed))
      pressure = routeOdds(x, s, via, 6, { atAccess })?.accessValue ?? 0
    if (pressure) {
      reward += pressure
      reason = 'Contest a central while the next agenda could decide the game.'
    }
  }
  if ((steal?.prize ?? 0) < r.goal - r.points)
    reward += grinderRun(x, s, via, buffer, clicks, budget.credits + budget.runCredits, damage, trash <= budget.credits)
  if (x.opponent?.list && cardHints[via]?.rdTop === 'order' && cardHints[via]?.runLane === 'rd') {
    // Reordering gives up this breach. If we can take points now
    // or can't get back in, prefer an ordinary run that saves the card.
    const reach = c.deck >= 3 && !(known && known.prize) ? followupReach(route.after, s, budget, route) : 0
    reward += 3.5 * reach - (1 - reach)
  }
  const endDamage = cardHints[via]?.powerRun ?? 0
  if (endDamage && (steal?.prize ?? 0) < r.goal - r.points) {
    if (buffer - target.shield < endDamage || r.handSize <= endDamage) return skip
    risk += endDamage * (r.handSize <= 3 ? 7 : 3)
  }
  // A successful run elsewhere can reveal the R&D top. A fresh
  // observation is worth more while we can act before the next draw.
  // Do not give the second breach credit for an unseen agenda.
  if (x.opponent?.list && clicks > 0 && c.deck && !v.successfulRun && !x.m.success && !x.rd?.[0] &&
      (cardHints[via]?.alternateAccess?.breach ?? s.id) !== 'rd' &&
      v.rig.some(t => !t.suppressed && !t.facedown && cardHints[t.id!]?.firstSuccessLookRD)) {
    const rd = x.server('rd')!
    if (canTakePoints(route.after, rd, { ...budget, credits: budget.credits + budget.afterRun, runCredits: 0, clicks: clicks - 1 }))
      reward += 2 * followupReach(route.after, rd, budget, route)
  }
  // A probe may still be worthwhile. The pre-install prize and its
  // scoring window cannot certify a steal after the board changes.
  if (route.pendingInstall) return plan(net(Math.min(reward, 10) - risk, tax), target.reason)
  const result = plan(net(reward - risk, tax), reason)
  if (window) result.window = window
  if (steal?.prize) result.prize = steal.prize
  return removal && removal.score > result.score ? removal : result
}

export function bestRun(x: Context, id: string, targets?: readonly string[]) {
  let best = skip
  for (const s of x.v.servers) {
    if ((targets && !targets.includes(s.id)) || !suitable(x, id, s)) continue
    const proposal = run(x, s, id)
    if (proposal.score > best.score) best = { ...proposal, breachServer: s.id }
  }
  return best
}

// Replicating Perfection unlocks remotes on any central attempt. Off
// the Grid instead requires a successful HQ run. Price both trips from
// the same budget before using the first click on the unlock.
export function unlockRemote(x: Context, blocked: Server[], best: Pick): Pick {
  const { v } = x, r = v.runner
  for (const site of blocked) {
    const grid = site.root.find(t => t.id === 'off_the_grid' && t.rezzed && !t.suppressed)
    const dest = grid ? { ...site, root: site.root.filter(t => t !== grid) } : site
    for (const action of v.actions) {
      if (action.kind !== 'run' || !action.server || grid && action.server !== 'hq') continue
      const from = x.server(action.server)
      if (!from || remote(from)) continue
      if (grid && (repeatsStop(x, from, '') || from.root.some(t => t.rezzed && t.id === 'crisium_grid'))) continue
      // Even a central with no cards can unlock the contest.
      const grip = r.hand.length
      const target = targetValue(x, from, '') ?? {
        reward: 0, reason: '', risk: 0, grip, shield: 0, atAccess: grip,
        event: false, repeat: false, extra: 0, charge: false, trashCost: 0, unknown: 0,
      }
      const passage = estimatePassage(x, from, '', target)
      if (passage?.pendingInstall) continue
      const outer = from.ice.at(-1)
      const stop = !grid && outer?.rezzed && !encounterDrain(outer) && !encounterFee(outer) &&
        iceEffects(outer, from, v)[0]?.end === 'run'
      const first = passage ?? (stop ? { grip, clicks: r.clicks - 1, damage: 0, spent: 0, risk: 0.25, tags: 0 } : undefined)
      if (!first || first.tags || first.clicks < 1) continue
      const hand = first.grip - first.damage, credits = r.credits - first.spent
      if (hand < 0 || credits < 0 || passage && centralRisk(x, from, hand, '')) continue
      const runner = { ...r, hand: r.hand.slice(0, hand), credits, clicks: first.clicks }
      const next = { ...x, v: { ...v, runner }, m: { ...x.m, success: x.m.success || !!passage } }
      const second = run(next, dest)
      const score = second.score - 1.3 - Math.max(0, first.risk) - 0.6 * first.spent - first.damage
      if (score > best.score) best = { action, window: second.window, ...plan(score, msg('Prepare to breach {0} for this objective.', serverName(site.label))) }
    }
  }
  return best
}
