import { removesNow } from './reactiveInstall.ts'
import { incomePrograms, leaveValue, paidTrash } from './payout.ts'
import { payoffChoice } from './rigPayoffs.ts'
import { baseDesign } from '../../reboot.ts'
import { damageEngine, exposedAfterSteal, grinderTrash, resetPriority, resetStack } from './grinder.ts'
import { breakerChoice } from './encounter.ts'
import { virusPriority } from '../breakDiscounts.ts'
import { flatlineBlocked, meatShield, stealGrip } from '../historicalDamage.ts'
import { cardHints } from '../../registry.ts'
import { cards } from '../../catalog.ts'
import type { Action, Face } from '../../types.ts'
import { backupCards, expressCredits, salvageDiscount } from '../../heist/systems.ts'
import type { Context } from '../context.ts'
import { backupDraw, dangerousAssets, systemReady, upgradeValue } from './systems.ts'
import { historicalChoice, lethalInstall } from './historical.ts'
import { cashEvents, corpTraits } from '../traits.ts'
import { breakPriority, classes, encounterInstallCost, lethalSubs, planBreak, price, rowEffect, supports } from '../encounters.ts'
import { playValue, batchValue, discardInstallValue, setupReason, installValue } from './cards.ts'
import { canRefreshIncome, programFits, programPrice, spentIncome, worthProgramDiscount } from './programs.ts'
import { prepChoice } from './heist.ts'
import { canRecharge, coreCost, lethalCore, padma } from './core.ts'
import { centralPrizes, opensWinningRun, remainingFee, strandsSteal } from './prizes.ts'
import { followupReach, run } from './runs.ts'
import { escapeRun } from './escape.ts'
import { endDamage } from './boundary.ts'
import { saveForWinningRun } from './plans.ts'
import { decoderPassTag, fundedDecoder, saveBypass } from './ice.ts'
import { pinholePick } from './pinhole.ts'
import { remoteDenial } from './denial.ts'
import { localGripFee, runnerPointTax, stealClicks } from './targets.ts'
import { deferAccess, deferredRoots, hasServerStealTax } from '../serverSteal.ts'
import { afterSteal, clicksToClear, trashCredits, ambushBuffer, paySteal, stealFee, canPayDamageToll, canRecover, centralRisk, encounterBudget, exposedAgenda, installedTrashDamage, lethalTagOperation, matchingDepth, payToll, possibleStealThreat, responseRisk, runShield, scoreDamage, scoreExposure, stealDamage, successHitRisk, tagDamage, upgradeDamage, valuable, winningArchives } from './targets.ts'
import { bank, counters, has, plan, type Plan, remote, skip, spec, stealValue, strength, threat } from '../shared.ts'

function remainingRisk(x: Context) {
  const run = x.v.run
  if (!run) return 0
  const s = x.server(run.server)
  // Avoid voluntarily emptying the grip with more ice still to pass.
  return Math.max(ambushBuffer(x, s), run.position > 1 ? 1 : 0)
}

function trashFunds({ v }: Context) {
  return (
    trashCredits(v, v.focus) +
    bank(v, 'fencer_fueno') +
    bank(v, 'penumbral_toolkit') +
    (v.run?.credits || 0) +
    v.runner.other.reduce((n, f) => n + counters(f, 'credit'), 0)
  )
}

function passSkunkworks(x: Context, a: Action) {
  const { v } = x, r = v.runner
  const s = x.server(v.run?.server)
  const hosted = v.run?.credits ?? 0
  const cost = a.creditCost ?? 0
  const first = v.heist?.systems?.expressServer
  const income = systemReady(v, 'express') && first && first !== s?.id ? expressCredits : 0
  const fundsAfter = r.credits + trashFunds(x) + income - cost
  if (a.mode === 'end') return plan(0, 'Save the toll for a run that can reach an agenda.')
  const freeTrash = has(v.rig, 'gourmand') || (has(v.rig, 'carnivore') && r.hand.length >= 2)
  if (
    s && remote(s) && s.root.length === 1 && !v.mission && !v.heist?.targets.includes(s.id) && !freeTrash &&
    fundsAfter < 3 - (systemReady(v, 'salvage') ? salvageDiscount : 0) && x.m.runCard !== 'clean_getaway'
  )
    return plan(-1, 'This remote contains only the upgrade, and you cannot afford to trash it.')
  const fee = cardHints[v.focus?.id ?? '']?.approachToll
  const pay = x.opponent?.list && fee && s ? payToll(x, s, fee, r.clicks, r.credits, hosted)
    : hosted >= 3 || r.credits > 8 || (r.clicks === 2 && responseRisk(x, r.hand.length, r.credits))
  return plan(
    (cost > 0) === pay ? 9 : 7,
    cost > 0 ? 'Keep your clicks for after the breach.' : 'Spend clicks to keep credits for the breach.',
  )
}

export function accessChoice(x: Context, a: Action, source: string) {
  const { v } = x, r = v.runner
  const more = v.accessing && (v.accessing.total ?? 0) > v.accessing.index
  if (a.access === 'steal') {
    if ((x.opponent?.list || stealGrip(source) || baseDesign(v.corp.identity.id!) === 'jinteki_personal_evolution') &&
        r.points + stealValue(source, v.accessing?.from === 'archives') - runnerPointTax(x) < r.goal &&
        v.actions.some(t => t.access === 'leave')) {
      const cash = a.poolAfter ?? r.credits - Math.max(0, (a.creditCost ?? 0) - (v.run?.credits ?? 0))
      const site = x.server(v.accessing?.from)
      const after = afterSteal(x, r.clicks - stealClicks(source, site), cash)
      const hand = r.hand.length - stealGrip(source, site) - localGripFee(site)
      const remaining = site && more ? upgradeDamage(x, site, after.clicks) : 0
      const survives = hand - stealDamage(x, source) - scoreDamage(x) - after.damage - remaining
      if (survives < 0 || exposedAfterSteal(x, survives, after.clicks))
        return plan(-50, 'Decline the extra cost when stealing would flatline you.')
    }
    return plan(25, source === 'offworld_office'
      ? 'Only the Corp can earn that bonus. Steal Offworld Office for 2 points.'
      : 'Steal this agenda to put it in your score area. You get its points even if the Corp never advanced it.')
  }
  if (a.access === 'leave') return plan(leaveValue, v.actions.some(t => t.access === 'trash' && (t.creditCost ?? 0) > 0)
    ? 'Save the credits for another run.'
    : 'Access lets you see the card. Leave it where it is to finish this access.')
  if (a.access === 'ability') {
    if (a.accessSource === 'carnivore') return plan(-1, 'Keep the cards in your grip.')
    if (x.opponent?.list && a.accessSource === 'cupellation' &&
        x.roots.some(f => f.uid === v.focus?.uid) && ((cards[source]?.trash ?? 0) > 1 || installedTrashDamage(x))) {
      const after = a.poolAfter ?? r.credits - Math.max(0, 1 - (v.run?.credits ?? 0))
      if ((!r.clicks && responseRisk(x, r.hand.length, after)) ||
          (v.accessing?.total && v.accessing.index < v.accessing.total && after < remainingFee(x)))
        return plan(-1, 'Reserve the credits for the next access or the Corp’s response.')
      return plan(15, 'Pay 1 credit to host this installed card on Cupellation for your next breach of HQ.')
    }
    return plan(1, 'Use the access ability.')
  }
  if (a.access === 'trash') {
    const danger = grinderTrash(x, a)
    if (danger) return danger
    const hit = cardHints[source]?.taggedSuccessMeat
    if (hit && r.tags && v.run && v.focus?.rezzed && !v.focus.suppressed &&
        !a.accessSource && !flatlineBlocked(v)) {
      const short = endDamage(x, '') - meatShield(v) - r.hand.length
      // Prefer surviving an access already in progress. A small margin
      // over leaving avoids rewarding a new run for creating this risk.
      if (short > 0 && hit >= short + installedTrashDamage(x))
        return plan(leaveValue + 1, 'Deny the Corp a useful card and make progress with trash abilities.')
    }
    const gripCost = cardHints[a.accessSource ?? '']?.trashWithGrip ?? 0
    if ((x.opponent?.list || (x.hard && v.heist?.job === 'hq' && v.heist.systems)) &&
        x.roots.some(f => f.uid === v.focus?.uid)) {
      const damage = x.opponent?.list ? installedTrashDamage(x)
        : x.roots.filter(f => f.id === 'hostile_architecture' && f.rezzed).length * 2
      const selfFee = v.focus?.rezzed && !v.focus.suppressed && cardHints[source]?.localGripFee
      if (x.opponent?.list && selfFee && !a.accessSource) {
        const site = x.server(v.accessing?.from)
        const remaining = site && more ? upgradeDamage(x, site, r.clicks) : 0
        if (r.hand.length - selfFee < damage + remaining)
          return plan(-50, 'Keep the two cards needed to survive the rest of the breach.')
      }
      if (r.hand.length - gripCost + backupDraw(v) < damage)
        return plan(-50, 'Trashing an installed card could let Hostile Architecture flatline you.')
    }
    if (gripCost) {
      const left = r.hand.length - gripCost
      if (x.hard && cards[source]?.type === 'upgrade' &&
          left < ambushBuffer(x, x.server(v.run?.server)))
        return plan(-50, 'Save cards for damage from the remaining accesses.')
      if (x.opponent?.list) {
        const hit = scoreExposure(x)
        const threat = Math.max(r.tags ? Math.max(tagDamage(x, r.tags), hit.tagged) : hit.clean,
          scoreDamage(x) + afterSteal(x, 0, 0).damage)
        const installed = x.roots.some(f => f.uid === v.focus?.uid)
        if (left + Math.min(r.clicks, r.deck) < threat ||
            (!installed && (left < threat || left + r.deck < hit.future)))
          return plan(-10, 'Keep the grip for damage from a steal or the next score.')
        const cash = v.actions.find(t => t.access === 'trash' && !t.accessSource)
        if (cash && (cash.creditCost ?? 0) <= gripCost + trashFunds(x) &&
            (cash.poolAfter ?? r.credits - (cash.creditCost ?? 0)) >= remainingFee(x))
          return plan(-1, 'The same trash costs less in credits than replacing these cards.')
      }
      const priority = ['manegarm_skunkworks', 'nico_campaign', 'regolith_mining_license'].includes(source)
      const afford = x.m.runCard === 'overclock' || r.credits >= (priority ? 3 : 6)
      return plan(afford ? 8 : -1, 'Spend cards from grip to deny the Corp this card.')
    }
    if (a.accessSource === 'gourmand')
      return plan(11, 'Trash a card without spending credits and replace the card in your grip.')
    if (opensWinningRun(x, a)) return plan(10, 'Clear the way to a known winning agenda on the next run.')
    const funds = trashFunds(x)
    const fee = Math.max(0, (a.creditCost ?? 0) - funds)
    if (x.hard && v.accessing?.total && v.accessing.index < v.accessing.total &&
        a.creditCost && source !== 'magistrate_revontulet') {
      const reserve = remainingFee(x)
      // Run credits can pay for either action. Trash-only credits can cover
      // this card without consuming the reserve for the remaining accesses.
      if (r.credits + (v.run?.credits ?? 0) >= reserve && r.credits + funds - a.creditCost < reserve)
        return plan(-1, 'Keep enough credits to steal an agenda on the next access.')
    }
    if (!r.clicks && r.credits >= 8 && responseRisk(x, r.hand.length, r.credits - fee))
      return plan(-5, 'Keep enough cards or credits to survive the Corp’s response to a successful run.')
    const backup = systemReady(v, 'backup') && r.deck > 0 && r.hand.length < r.handSize
    const urgent = (v.heist?.job === 'hq' && v.heist.systems && dangerousAssets.has(source)) ||
      (x.opponent?.list && source === 'magistrate_revontulet' && v.focus?.rezzed && !v.focus.suppressed)
    const upgrade = upgradeValue(v, source)
    // Cash spent trashing an incidental HQ or R&D card can strand the
    // very next steal or a Sure Gamble, especially late in a race.
    if (x.hard && v.heist?.job === 'hq' && fee && !urgent &&
        !x.roots.some(f => f.uid === v.focus?.uid) && r.credits - fee < 7)
      return plan(-1, 'Keep cash for the next steal or Sure Gamble.')
    // Pinhole can access a card installed outside the attacked server.
    const focus = v.focus
    const site = focus && v.servers.find(s => s.root.some(t => t.uid === focus.uid))
    if (x.hard && site && focus && hasServerStealTax(source) && strandsSteal(x, site, focus.uid, a.poolAfter ?? r.credits - fee))
      return plan(-1, 'Save the credits needed to steal an agenda.')
    const denial = site && focus ? remoteDenial(x, site, focus) : 0
    const damage = x.skirmish && site && focus ? damageEngine(site, focus) : 0
    // An installed defense can tax every future steal at this site.
    const protection = x.opponent?.list && site && corpTraits.protectsAccess.has(source) ? 6 : 0
    const benefit = (upgrade ?? (urgent ? 10 : valuable(source, !!site))) + damage
    return plan(
      paidTrash(x, benefit, fee, r.credits, denial + protection) + (backup ? backupCards : 0),
      protection ? 'Trash this defense so it cannot protect the next agenda.' :
        denial ? 'Empty this iced remote to weaken the Corp’s operations.' :
        upgrade ? 'Trash this upgrade to switch off its effect for the rest of the finale.' :
        backup ? 'Deny this card and draw with Backup.' : 'Deny the Corp a useful card and make progress with trash abilities.',
    )
  }
}

function abilityChoice(x: Context, a: Action, source: string, id: string) {
  const { v } = x, r = v.runner
  if (a.pickPurpose === 'preventDamage' && typeof a.mode === 'number')
    return plan(a.mode * 5, 'Spend power counters to protect the grip.')
  if (x.hard && v.heist?.job === 'hq' && source === 'airbladex_jsrf_ed' && a.answer === false) {
    const ice = x.face(v.run?.ice)
    // Saisentan adds damage only if a subroutine trashes a grip card.
    if (ice?.id === 'saisentan' && (runShield(x) >= 3 || price(x, ice, x.server(v.run?.server)) <= r.credits))
      return plan(10, 'Save AirbladeX. You can stop the damage from all three subroutines.')
  }
  if (a.kind === 'select' && canRecharge(x) && (source === padma || source === 'orca')) {
    const power = counters(x.face(a.card), 'power')
    if (id === 'coalescence')
      return plan(r.credits < 6 ? 10 : 5, 'Turn the new counter into two credits during this run.')
    if (id === 'devadatta_drone')
      return plan(power === 1 ? 8 : 4, 'Keep the drone charged for another R&D breach.')
    if (id === 'airbladex_jsrf_ed' && v.heist?.plan === 'damage')
      return plan(power <= 3 ? 6 : 2, 'Recharge your protection against net damage.')
  }
  if (source === 'baker' && a.pickPurpose === 'targetServer') {
    const hq = a.mode === 'hq'
    if (a.mode === 'stay')
      return plan(v.corp.discard.some((f) => spec(f)?.type === 'agenda') ? 15 : 0, 'Check Archives.')
    const repeated = x.m.reached?.[hq ? 'hq' : 'rd']
    return plan(
      (hq ? (v.corp.hand.length ? (has(v.rig, 'docklands_pass') ? 8 : 4) : -1) : 5) - (repeated ? 3 : 0),
      'Approach a central server through Archives without encountering its ice.',
    )
  }
  if (cardHints[source]?.bypassIce) {
    const ice = x.face(v.run?.ice), site = x.server(v.run?.server)
    if (a.mode === 'decline' && ice && site && decoderPassTag(ice) &&
        fundedDecoder(x, ice, site, x.m.runCard ?? '', encounterBudget(v)))
      return plan(15, 'Keep your resources for the next window.')
    if (x.opponent?.list && a.mode === 'decline' && v.focus && saveBypass(x, v.focus))
      return plan(15, 'Save the bypass for ice deeper inside this server.')
    if (a.mode === 'spend' || a.mode === 'remove')
      return plan(a.mode === 'spend' ? 12 : 9, 'Bypass the ice without breaking subroutines. Spend a counter before giving up the whole program.')
  }
  if (x.opponent?.list && cardHints[source]?.rdTop === 'order') {
    const rd = x.server('rd')!
    const budget = { hand: r.hand.length, credits: r.credits, clicks: r.clicks, runCredits: 0, afterRun: 0 }
    if (a.answer !== undefined) {
      const now = centralPrizes(x, rd, x.m.runCard ?? '', { ...budget, runCredits: v.run?.credits ?? 0 })
      const follow = r.clicks && (counters(v.focus, 'power') >= 2 || !rd.ice.length ||
        followupReach(x, rd, budget) > 0.5)
      const order = !!follow && !now?.prize
      return plan(a.answer === order ? 10 : 0, 'Replace this breach only while there is time to reach the reordered cards.')
    }
    if (a.deckPosition && cards[id]?.type === 'agenda') {
      const next = exposedAgenda(x, rd, { uid: '', id }, { ...budget, clicks: Math.max(0, r.clicks - 1) })
      return next ? plan(10 + next.score, 'Put the best payable agenda first for the next breach.') : skip
    }
  }
  if (cardHints[source]?.rdTop === 'trashOne' && a.cardPick) {
    if (x.rd && a.deckPosition && r.clicks) {
      const rd = x.rd.filter((_, i) => i !== a.deckPosition! - 1)
      const corp = { ...v.corp, deck: v.corp.deck - 1, discard: [...v.corp.discard, { uid: '', id }] }
      const next = { ...x, rd, v: { ...v, phase: 'action' as const, run: undefined, corp } }
      let value = 0
      for (const site of ['rd', 'archives']) {
        const line = run(next, x.server(site)!)
        if (line.prize && line.score > 0) {
          const win = r.points + line.prize >= r.goal
          value = Math.max(value, (win ? 90 : 20 + line.prize * 6) + line.score / 10)
        }
      }
      if (value) return plan(value, 'Leave the most reachable points across R&D and Archives.')
    }
    const top = cards[id]
    return plan(
      top?.type === 'agenda' ? 15 : valuable(top?.id || ''),
      'An agenda moved to Archives can be stolen on the next run.',
    )
  }
  if (typeof a.mode === 'number' && (source === 'the_twinning' ||
      (v.heist && source === 'wake_implant_v2a_jrj' && v.run?.server === 'rd')))
    return plan(a.mode, 'Use counters for additional central accesses.')
  if (v.heist && source === 'lie_low' && a.pickPurpose === 'mode') {
    const clear = (r.tags ?? 0) >= 2 || (r.tags === 1 && (!r.deck || !r.clicks || r.credits < 2))
    return a.mode === (clear ? 'remove-tags' : 'draw')
      ? plan(10, clear ? 'Clear tags before the Corp can use them.' : 'Refill your grip.')
      : skip
  }
  // The amount prompt has no focus, but the played event is still resolving.
  if (v.heist && !source && !a.pickPurpose && typeof a.mode === 'number' &&
      r.other.some(f => f.otherZone === 'resolving' && f.id === 'lie_low'))
    return plan(a.mode * 5, 'Remove as many tags as possible.')
  if (source === 'bahia_bands' && a.pickPurpose === 'mode') {
    if (a.mode === 'remove-1-tag' && r.tags) return plan(12, 'Clear the tag before the Corp can use it.')
    if (a.mode === 'draw-2-cards') return plan(10, setupReason)
    return plan(a.mode === 'install-at-a-1-credit-discount' ? 7 : 0, setupReason)
  }
  if (source === 'solidarity_badge' && r.tags)
    return plan(a.mode === 'untag' ? 10 : 0, 'Clear a tag without spending a click.')
  if (source && cardHints[source]?.discount?.onEncounter && a.answer) {
    const t = x.face(v.run?.ice)
    if (!t || strength(t) <= 0) return skip
    const site = x.server(v.run?.server)
    const credits = r.credits + (v.run?.credits ?? 0)
    const use = x.hard && site && v.focus
      ? !!planBreak(x, t, site, x.m.runCard, undefined, { credits }).used[v.focus.uid] : undefined
    const helps =
      t.hosted?.some((f) => f.id === 'chisel') ||
      has(v.rig, 'arruaceiras_crew') ||
      (use ?? (x.breakers.some((b) => supports(b.id!, t) && strength(b) < strength(t)) &&
        price(x, t, site) !== 0))
    return helps ? plan(6, 'Expose ice to Chisel or reduce the cost of breaking it.') : skip
  }
  if (a.pickPurpose === 'order' && id && cardHints[id]?.discount?.onEncounter)
    return plan(12, 'Reduce strength before resolving other encounter abilities.')
}

export function installedValue(x: Context, a: Pick<Action, 'card'>, id: string) {
  if (x.opponent?.list) {
    const f = x.face(a.card)
    // Trashing a host also loses the installed programs on it.
    if (f?.hosted?.some(t => t.hostedState === 'installed' && classes[t.id!])) return 10
    if (f && cardHints[id]?.powerIncome) return spentIncome(f) ? 0 : 7
    if (cardHints[id]?.virus?.cashPerCounter && counters(f, 'virus') >= 2) return 7
  }
  if (x.v.rig.some((t) => t.uid !== a.card && t.id === id)) return 1
  // Free the tutor's memory before selling a working engine to buy
  // the very same engine back. Duplicates are already discounted.
  if (incomePrograms.includes(id)) return 7
  if (classes[id]) {
    const useful = x.v.servers.some((s) => s.ice.some((ice) => ice.id && supports(id, ice)))
    return useful ? 10 : 6
  }
  return ['conduit', 'the_twinning', 'stargate'].includes(id) ? 9 : 3
}

export function gripValue(x: Context, id: string, duplicate: boolean) {
  if (x.v.heist?.centralRuns && (id === 'jeitinho' || id === 'deep_dive')) return 8
  // Keep a payoff for the first affordable sweep. The run planner
  // still prices all three centrals and the event before committing.
  if (x.opponent?.list && cardHints[id]?.allCentrals === 'access' && !duplicate) return 8
  if (x.opponent?.list && cardHints[id]?.matchCostLimit && !duplicate) return 8
  if (x.skirmish && resetStack(id) && !duplicate) return resetPriority(x) || 8
  if (cashEvents.has(id)) return 7
  if (duplicate && !worthProgramDiscount(x, id)) return 0
  if (!classes[id]) return installValue(x, id)
  const current = x.face(x.v.run?.ice)
  if (current && supports(id, current)) return 15
  const needed = x.v.servers.some((s) =>
    s.ice.some((ice) => ice.id && supports(id, ice) && !Number.isFinite(price(x, ice, s))),
  )
  if (needed) return 10
  return id === 'mayfly' ? 2 : 6
}

function cardChoice(x: Context, a: Action, id: string, f?: Face) {
  const { v } = x, r = v.runner
  if (a.pickPurpose === 'hostOnIce' || a.pickPurpose === 'markIce') {
    if (v.run?.ice && v.run.ice === a.card)
      return plan(20, 'Deal with the ice you are facing now.')
    const s = v.servers.find((s) => s.ice.some((t) => t.uid === a.card))
    if (!s || !f) return
    const cost = f.id ? price(x, f, s) : 3
    const score = Number.isFinite(cost) ? Math.min(cost, 6) : 9
    if (x.hard && cardHints[v.focus?.id ?? '']?.discount?.target === 'marked') {
      if (cardHints[f.id!]?.fracterOnly) return skip
      // A second copy is much more useful opening a different route
      // than duplicating coverage. Prefer ice we can actually reach.
      const others = s.ice.filter(t => t !== f && t.rezzed && !Number.isFinite(price(x, t, s))).length
      const active = remote(s) && s.root.some(t => counters(t) > 0)
      return plan(score + (active ? 3 : remote(s) ? -1 : 1) - others * 3,
        'Mark the ice blocking a central or an advanced remote you can reach.')
    }
    if (v.heist && v.focus?.id === 'pichacao')
      return plan((remote(s) ? 0 : 5) - score, 'Put Pichação on ice you can pass cheaply and often.')
    return plan(
      score + (s.id === 'rd' ? 1 : remote(s) && s.root.length ? 2 : 0),
      'Put the tool on the ice that would otherwise stop this run.',
    )
  }
  if (!id || !cards[id] || cards[id].side !== 'runner') return
  if (a.pickPurpose === 'install') {
    const fromGrip = r.hand.some(t => t.uid === a.card)
    if (lethalCore(r, id, fromGrip) || lethalInstall(x, id, fromGrip))
      return plan(-200, 'Choose an install that leaves you enough cards to survive.')
  }
  if (x.opponent?.list && !r.clicks && x.m.success && a.pickPurpose === 'install' &&
      r.hand.some(t => t.uid === a.card) && cards[id].type === 'resource' &&
      v.actions.some(t => t.mode === 'decline')) {
    const level = v.run || cardHints[x.m.runCard ?? '']?.alternateAccess ? possibleStealThreat(x) : threat(v)
    if (!successHitRisk(x, r.hand.length, r.credits, level) &&
        successHitRisk(x, r.hand.length - 1, r.credits - (a.installCost ?? 0), level))
      return plan(-50, 'Keep this card to survive a response if the last run finds points.')
  }
  if (a.pickPurpose === 'host' && x.opponent?.list && cardHints[v.focus?.id ?? '']?.hostDrawLimit) {
    if (!r.deck) return skip
    const spare = has(v.rig, id) || r.hand.some(t => t.id === id && t.uid !== a.card)
    return plan(6 - gripValue(x, id, spare), 'Exchange a spare card and keep the tools needed for the next run.')
  }
  const batch = x.opponent?.list && cardHints[v.focus?.id ?? '']?.batchPrograms
  if (batch && a.pickPurpose === 'host') {
    if (r.hand.length <= 2 || has(v.focus?.hosted ?? [], id)) return skip
    return plan(batchValue(x, id), 'Store a useful program and leave cards in the grip for damage.')
  }
  if (batch && a.pickPurpose === 'install' && !v.run)
    return classes[id] ? skip : plan(batchValue(x, id), 'Save the breaker until you encounter its ice.')
  if (a.pickPurpose === 'install' && v.run?.ice &&
      (batch || v.focus?.id === 'arissana_rocha_nahu_street_artist' ||
       v.focus?.id === 'self_modifying_code' || v.focus?.id === 'simulchip' ||
       x.opponent?.list && (cardHints[v.focus?.id ?? '']?.installHeapProgram ||
         cardHints[v.focus?.id ?? '']?.installHostedDiscount !== undefined))) {
    const ice = x.face(v.run.ice)
    if (ice) {
      const site = x.server(v.run.server)!
      const cost = x.opponent?.list && removesNow(x, id, ice, site)
        ? a.installCost ?? programPrice(v, id)
        : encounterInstallCost(x, id, ice, site, a.installCost)
      if (cost <= encounterBudget(v)) {
        // Arissana trashes ordinary programs. A trojan or a program
        // found with Self-modifying Code survives for the next run.
        const temporary = v.focus?.id === 'arissana_rocha_nahu_street_artist' &&
          id !== 'self_modifying_code' && !cards[id].subtypes.includes('trojan')
        return plan(30 - 0.2 * cost - (temporary ? 0.6 : 0), 'Install an affordable answer, preferably one you can keep.')
      }
    }
  }
  const installed = v.rig.some((t) => t.uid === a.card) || f?.hostedState === 'installed'
  // Don't sell the tool this run was priced with for an optional draw.
  if (installed && a.pickPurpose === 'trash' && v.focus?.id === 'knickknack_obrian' &&
      (classes[id] || cardHints[id]?.discount || f?.hosted?.length || f?.hostedState === 'installed'))
    return skip
  // A voluntary trade must improve the rig. The search comes after the
  // trash, so count only cards still possible from our own visible zones.
  if (installed && a.pickPurpose === 'trash' && v.focus?.id === 'world_tree' &&
      v.actions.some(option => option.mode === 'decline')) {
    if (!r.deck || !v.decklist || cards[id].set === 'heist' || classes[id]) return skip
    const seen = [...v.rig, ...r.hand, ...r.discard, ...r.scored, ...r.other]
    const better = Object.entries(v.decklist).some(([card, n]) =>
      cards[card].type === cards[id].type && !has(v.rig, card) && (cards[card].cost ?? 0) <= r.credits + 3 &&
      n > seen.filter(t => t.id === card).length && gripValue(x, card, false) > installValue(x, id) + 1)
    if (!better) return skip
  }
  if (a.pickPurpose === 'replace' || (a.pickPurpose === 'trash' && installed)) {
    const keep = installedValue(x, a, id)
    return plan(15 - keep, 'Keep the single copies that can get through known ice.')
  }
  // A spare in the grip does not replace a click-free install from the
  // heap. Recheck the actual rig after all the discards have resolved.
  const fromDiscard = a.pickPurpose === 'install' && x.opponent?.list && cardHints[v.focus?.id ?? '']?.discardInstall
  const duplicate = fromDiscard ? (has(v.rig, id) || has(x.breakers, id)) && !canRefreshIncome(v, id)
    : has(v.rig, id) || (!!f && !r.hand.includes(f) && has(r.hand, id))
  // All discards leave the grip together. Only the first selection
  // should nominate an install. Protect the other tools as usual.
  if (a.discardCount && a.discardCount === r.hand.length - r.handSize) {
    const value = discardInstallValue(x, id)
    if (value >= 4) return plan(20 + value + (cards[id].type === 'hardware' && value >= 5 ? 4 : 0),
      'Discard this card so you can install it without spending a click.')
  }
  if (a.pickPurpose === 'discard' || a.pickPurpose === 'trash')
    return plan(
      20 - gripValue(x, id, duplicate) + (id === 'steelskin_scarring' || id === 'strike_fund' ? 2 : 0),
      'Keep scarce tools and income in your grip.',
    )
  if ((a.pickPurpose === 'install' || a.pickPurpose === 'recover') && !installed) {
    if (fromDiscard && !programFits(v, id)) return skip
    // Saving a click on a bonus install is different from keeping a
    // useful card in grip. It still costs money and may displace a
    // working breaker, even the program that enabled the install.
    if (x.opponent?.list && a.pickPurpose === 'install' && cardHints[v.focus?.id ?? '']?.installPair) {
      if (a.replaces?.length || a.programInstall === 'required' && !programFits(v, id)) return skip
      const offer = playValue(x, { ...a, kind: 'play' }, id)
      return offer.score > 0 ? offer : skip
    }
    const value = gripValue(x, id, duplicate)
    if (fromDiscard && cards[id].type === 'hardware' && value >= 5)
      return plan(10 + value, 'Install the hardware now to save a click next turn.')
    return plan(value + Number(!duplicate), 'Prefer useful tools and breakers for the ice already on the table.')
  }
}

// Hermes can deny a score without entering the remote. With a click
// left, removing its last ice may let us steal the card instead.
function returnToHQ(x: Context, f: Face) {
  const { v, m } = x
  for (const site of v.servers) {
    if (!site.root.includes(f) && !site.ice.includes(f)) continue
    const ice = site.ice.includes(f)
    if (remote(site)) {
      const unknown = site.root.filter(t => !t.id && !m.checked?.includes(t.uid))
      const read = (t: Face) => m.agendas?.includes(t.uid) || spec(t)?.type === 'agenda' ? 1 :
        unknown.includes(t) ? x.agendaProbability(site) / unknown.length : 0
      if (!ice && (counters(f) || read(f) >= 0.6))
        return plan(10 + Math.min(4, counters(f)) + read(f), 'Return a potential agenda to HQ and remove its counters.')
      if (ice && v.active === 'runner' && v.runner.clicks > 0 && site.ice.length === 1 &&
          site.root.some(t => read(t) >= 0.6)) {
        const next = { ...x, v: { ...v, phase: 'action' as const, run: undefined } }
        if (run(next, { ...site, ice: [] }).score >= 8)
          return plan(18, 'Remove the last ice and run the scoring remote with a remaining click.')
      }
    }
    if (ice) {
      const central = site.id === 'hq' || site.id === 'rd'
      const value = central ? (site.id === 'rd' ? 5 : 4) + (site.ice.length === 1 ? 2 : 0)
        : remote(site) ? 3 : 1
      return plan(value, 'Force the Corp to reinstall ice or leave the server easier to breach.')
    }
    return plan(0, 'Return the unrezzed card to HQ.')
  }
}

export function runnerChoice(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x,
    r = v.runner
  if (v.run && cardHints[v.focus?.id ?? '']?.virus?.sharedBreak && a.kind === 'select' && f && counters(f, 'virus'))
    return plan(9 - virusPriority(f), 'Stop the dangerous subroutines using the available counters or credits.')
  if (v.heist && v.heist.job !== 'hq') {
    const decision = prepChoice(x, a, f?.id ?? a.id ?? '')
    if (decision) return decision
  }
  if (cardHints[v.focus?.id ?? '']?.hostInsteadOfSteal && a.answer !== undefined && v.accessing?.id) {
    const { id, from } = v.accessing, site = x.server(from)
    const rule = cardHints[id], wins = r.points + stealValue(id, from === 'archives') >= r.goal
    const fee = stealFee(x, counters(site?.root.find(f => f.id === id)), site)
    const payment = paySteal(x, { hand: r.hand.length, credits: r.credits,
      runCredits: v.run?.credits ?? 0, clicks: r.clicks, afterRun: 0 }, id, fee, site)
    const host = !payment || (rule?.psiToStealUninstalled && (!site || !remote(site))) ||
      (!wins && (fee || stealGrip(id, site) || rule?.stealCost || rule?.stealDamage || rule?.stolenPoints ||
        afterSteal(x, r.clicks, r.credits).damage || scoreDamage(x) ||
        (x.opponent?.list && x.opponent.possible('punitive_counterstrike'))))
    return plan(a.answer === !!host ? 12 : 0, host
      ? 'Host the agenda to avoid the cost or consequences of stealing.'
      : 'Steal the visible agenda.')
  }
  const identity = cardHints[v.focus?.id ?? '']
  if (identity?.stealTagOrMeat && v.actions.length === 2 && v.actions.every(t => t.kind === 'choice')) {
    const hit = Math.max(0, identity.stealTagOrMeat.damage - meatShield(v))
    const clear = clicksToClear((r.tags ?? 0) + 1, r.credits) <= r.clicks
    const takeTag = hit > r.hand.length || hit > 0 && clear && r.hand.length < hit + 2
    return plan((a === v.actions[identity.stealTagOrMeat.tagChoice]) === takeTag ? 12 : 0,
      'A tag costs one click and two credits to remove later.')
  }
  if (identity?.firstCentralCorpDraw && a.answer !== undefined) {
    const agenda = cards[x.rd?.[0] ?? '']?.type === 'agenda'
    const take = v.corp.deck <= identity.firstCentralCorpDraw ||
      (v.run?.server === 'rd' ? !agenda && (!!x.rd?.[0] || v.corp.hand.length >= v.corp.handSize) :
        v.run?.server === 'hq' && agenda || v.corp.hand.length >= v.corp.handSize)
    return plan(a.answer === take ? 10 : 0, 'Use the optional effect this card offers.')
  }
  const tags = identity?.avoidPointTags
  if (tags && v.phase === 'choice' && v.actions.length === 2 && v.actions.every(t => t.kind === 'choice')) {
    const total = (r.tags ?? 0) + tags.count
    const safe = clicksToClear(total, r.credits) <= r.clicks ||
      (!x.opponent?.tagPlan && tagDamage(x, total) <= r.hand.length)
    return plan((a === v.actions[tags.tagChoice]) === safe ? 12 : 0, 'A tag costs one click and two credits to remove later.')
  }
  if (v.phase === 'access') return accessChoice(x, a, v.focus?.id ?? '')
  if (v.run?.ice && a.subIndex !== undefined) {
    const ice = x.face(v.run.ice)
    const fx = ice?.subs?.[a.subIndex] && rowEffect(ice, a.subIndex, v)
    if (x.hard && ice && fx?.damage && lethalSubs(ice, x.server(v.run.server)!, v))
      return plan(20 + fx.damage, 'Stop the dangerous subroutines using the available counters or credits.')
    return plan(
      x.opponent?.list && fx?.core ? 16 : breakPriority(x, x.server(v.run.server)!, fx),
      'Prioritize effects that block access, damage you or remove a program.',
    )
  }
  if (x.opponent?.list && f && v.run?.ice === f.uid && v.focus?.id &&
      removesNow(x, v.focus.id, f, x.server(v.run.server)!))
    return plan(30, 'Put the tool on the ice that would otherwise stop this run.')
  const iceDecision = breakerChoice(x, a, f)
  if (iceDecision) return iceDecision
  const source = v.focus?.id ?? ''
  const id = f?.id ?? a.id ?? ''
  if ((identity?.firstHQExpose || identity?.clickExpose || identity?.trashExpose || identity?.exposeCount) && a.kind === 'select' && f)
    return plan(f.id || f.seenId ? 0 : 2 + counters(f) + Number(x.roots.includes(f)), setupReason)
  if (cardHints[source]?.replaceArchivesReturnTop && v.run?.server === 'archives') {
    // Recycling replaces the whole breach. Repeatedly returning a
    // transaction can fund the Corp forever and hide a facedown prize.
    const archiveHit = (t: Face) => t.id === 'shock' || t.id === 'breached_dome'
    const budget = { hand: r.hand.length, clicks: r.clicks, credits: r.credits, runCredits: v.run.credits ?? 0, afterRun: 0 }
    if (f && archiveHit(f) && v.corp.discard.filter(archiveHit).length > r.hand.length + runShield(x) &&
        !winningArchives(x, x.server('archives')!, v.corp.discard, budget))
      return plan(15, 'Avoid damage that could leave too few cards to survive this run.')
    return a.mode === 'decline' ? plan(10, 'Check Archives.') : skip
  }
  const hit = cardHints[source]?.successDamage
  if (hit && a.answer === false && saveForWinningRun(x, hit.damage, hit.preventCost))
    return plan(15, 'Take survivable damage to keep the winning steal affordable next turn.')
  if (source === 'hermes' && f && x.opponent?.list) return returnToHQ(x, f)
  if (source === 'pinhole_threading' && a.pickPurpose === 'access' && f && x.opponent?.list)
    return pinholePick(x, f)
  if (a.pickPurpose === 'access' && f && deferAccess(f) && x.roots.includes(f)) {
    const last = deferredRoots(x.roots)
    return plan(-last.indexOf(f) / last.length, 'Save the credits needed to steal an agenda.')
  }
  const extraCost = cardHints[source]?.access?.cost
  if (x.opponent?.list && extraCost && v.run?.phase === 'breach' && a.answer !== undefined &&
      encounterBudget(v) - extraCost < remainingFee(x))
    return plan(a.answer ? -1 : 5, 'Save the credits needed to steal an agenda.')
  if (x.opponent?.list && a.pickPurpose === 'access' && (id === 'ganked' || cardHints[id]?.optional?.kind === 'ambush') &&
      cards[id].type === 'upgrade') return plan(-1, 'Take the agenda before a damaging upgrade can consume your remaining clicks.')
  if (x.opponent?.list && a.pickPurpose === 'mode' && typeof a.mode === 'number' && !source) {
    const limit = cardHints[v.runSource?.id ?? '']?.matchCostLimit
    if (limit && v.actions.some(t => t.mode === 'unmatched'))
      return plan(3 * matchingDepth(v, limit, a.mode), 'Choose the printed cost that reveals the most cards from R&D.')
  }
  if (x.hard && a.pickPurpose === 'access' && f && v.corp.discard.some(t => t.uid === f.uid)) {
    const archives = x.server('archives')!
    const budget = {
      hand: r.hand.length, clicks: r.clicks, credits: r.credits, runCredits: v.run?.credits ?? 0, afterRun: 0,
    }
    const win = winningArchives(x, archives, [f], budget)
    if (win) return win
    if (x.opponent?.list && cards[id]?.type === 'agenda' && exposedAgenda(x, archives, f, budget)) {
      const line = centralPrizes(x, archives, '', budget, f.uid)
      if (line?.prize && r.points + line.prize >= r.goal) return plan(42, line.reason)
    }
  }
  if ((v.heist?.centralRuns || (x.hard && f?.otherZone === 'aside')) &&
      a.pickVerb === 'Access' && f && cards[id]?.type === 'agenda') {
    // Deep Dive sets these cards aside, so R&D root upgrades do not apply.
    const value = exposedAgenda(x, { id: 'rd', label: 'R&D', ice: [], root: [] }, f, {
      hand: r.hand.length, clicks: r.clicks - Number(v.actions.some(t => t.mode === 'decline')),
      credits: r.credits, runCredits: 0, afterRun: 0,
    })
    return value ? plan(20 + value.score, 'Take an agenda you can steal from the set-aside cards.') : skip
  }
  // Mutual Favor sets the revealed breaker aside before offering the install.
  if (cardHints[source]?.findBreaker && a.answer) {
    const id = r.other.at(-1)?.id
    if (id && lethalCore(r, id, false))
      return plan(-200, 'Take the breaker into your grip until you can survive its install effect.')
    if (id && x.opponent?.list && (x.m.success || v.successfulRun) &&
        !canRecover(x, r.hand.length - coreCost(id), r.credits - programPrice(v, id), r.clicks) &&
        canRecover(x, r.hand.length + 1, r.credits, r.clicks))
      return plan(-50, 'Keep the breaker in your grip and save the install cost to survive the Corp’s response.')
  }
  if (cardHints[source]?.approachToll && a.pickPurpose === 'mode')
    return passSkunkworks(x, a)
  if (v.heist?.job === 'hq' && v.heist.systems && source === 'nightmare_archive' && a.pickPurpose === 'mode') {
    const endure = r.hand.length > 0 && r.handSize > 2
    if (endure && a.mode === 'damage')
      return plan(7, 'Take 1 core damage to keep your points. This also makes Ontological Dependence easier to score.')
    if (!endure && a.mode === 'score')
      return plan(7, 'Accept the −1 point to protect your grip and its size limit.')
  }
  const effect = a.subEffect
  const s = x.server(v.run?.server)
  if (s && v.run && a.mode === 'damage' && effect?.damage && v.actions.some(t => t.subEffect?.end)) {
    const hand = r.hand.length - effect.damage
    return canPayDamageToll(x, s, x.m.runCard ?? '', hand, runShield(x), v.run.position > 1) &&
      !(x.opponent?.list && v.run.position === 1 && escapeRun(x, s, hand, 0))
      ? plan(1, 'Stay in the run.')
      : plan(-50, 'Avoid a damage toll that leaves too few cards for a safe breach.')
  }
  if (x.hard && s) {
    if (effect?.damage && centralRisk(x, s, r.hand.length - effect.damage, x.m.runCard ?? '') === 'steal')
      return plan(-50, 'Avoid a damage toll that leaves too few cards for a safe breach.')
    if (v.run?.phase === 'success' && a.pickPurpose === 'install' && r.hand.some(t => t.uid === a.card) &&
        centralRisk(x, s, r.hand.length - 1, '') === 'steal')
      return plan(-50, 'Keep this card until after access so you can survive an agenda steal.')
  }
  if (effect?.damage && r.hand.length + (v.run ? runShield(x) : 0) < effect.damage + (x.hard ? remainingRisk(x) : 0))
    return plan(-50, 'Avoid damage that could leave too few cards to survive this run.')
  if (a.mode === 'end' || effect?.end)
    return plan(-2, x.opponent?.list ? 'End the run if the cost of continuing is too high.' : 'Prefer to keep the run going.')
  if (effect?.tag || ((a.creditCost || a.clickCost) && v.actions.some(t => t.subEffect?.tag))) {
    if (v.active === 'corp' && !r.tags && cardHints[source]?.avoidSuccessTag && v.corp.clicks &&
        v.corp.hand.length && lethalTagOperation(x, r.hand.length, v.corp.credits + v.corp.clicks - 1))
      return plan(a.mode === 'pay' ? 15 : -1, 'Pay to avoid a tag the Corp could turn into lethal damage.')
    const accept = r.clicks > 0 || (r.credits < 10 && !has(v.rig, 'telework_contract'))
    return plan(!!effect?.tag === accept ? 8 : 4, 'A tag costs one click and two credits to remove later.')
  }
  if (a.pickPurpose === 'jackOut') {
    const next = x.face(v.run?.ice)?.subs?.[1]
    const leave = x.hard && source === 'karuna'
      ? !next?.broken && r.hand.length + runShield(x) < 2 + remainingRisk(x)
      : r.hand.length < (x.hard ? 2 : 3)
    return plan(a.answer === leave ? 12 : 1, leave ? 'Jack out to protect your grip.' : 'Stay in the run.')
  }
  return payoffChoice(x, a, f) ?? historicalChoice(x, a, source, id, f) ?? abilityChoice(x, a, source, id) ?? cardChoice(x, a, id, f)
}
