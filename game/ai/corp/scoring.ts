import { flatlineBlocked } from '../historicalDamage.ts'
import { baseDesign } from '../../reboot.ts'
import { quote } from '../resources.ts'
import { cardHints } from '../../registry.ts'
import { goal } from '../../story/setup.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { iceEffects, iceTypes } from '../encounters.ts'
import { encounterBudget, paySteal, stealFee } from '../runner/targets.ts'
import { counters, firstAgendaDamage, has, isAgenda, left, plan, type Plan, printedScoreDamage, remote, skip, spec, stealValue } from '../shared.ts'
import { agendaRisk, centralAccesses } from './agendaRisk.ts'
import { agendaTargets } from './agendaRewards.ts'
import { blocksByClicks, iceThreat, scoringDefense, serverDefense, rezPrice } from './defense.ts'
import { centralDanger, centralExposure } from './centralAccess.ts'
import { revealRisk } from './revealRisk.ts'
import { centralRace, forceContest, installDanger, winningContest } from './contest.ts'
import { followUp } from './followUp.ts'
import { buyClicks, extraAdvance } from './mirrormorph.ts'
import { unsafeArcology } from './drawCount.ts'
import { archivePrize } from './regenesis.ts'
import { immediateIncome, startIncome } from './turnAssets.ts'

export const defaultServer: Server = { id: 'new', label: 'New remote', root: [], ice: [] }

export const fortress = (x: Context) => x.hard && x.m.corpStyle?.fortress
export const incomeOnAdvance = (x: Context) =>
  x.v.corp.identity.id === 'weyland_consortium_built_to_last' ? 2 : 0
export const bonusAdvance = (x: Context) => x.v.corp.hand.filter((f) => f.id === 'seamless_launch').length
// Search short scoring lines. A tool either places counters, gives extra
// clicks, or does both. Only known cards and current credits enter the
// calculation; an unknown draw never completes a line.
type Tool = { uid: string; clicks: number; cost: number; amount: number; more?: string[] }
export const protectedRemotes = (x: Context) =>
  x.v.servers.filter((s) => remote(s) && s.root.length && s.ice.length).length
const onBoard = (x: Context) => x.v.servers.reduce((sum, s) => sum + s.root.length + s.ice.length, 0)
// A delayed install is marked on the specific card until the end of the turn.
export function deferredScore(x: Context, f: Face) {
  return x.v.choices?.some(t => {
    const effect = cardHints[t.id]?.advancedInstall
    return t.card === f.uid && ((effect?.from === 'hq' && effect.delayed) ||
      ['mushin_no_shin', 'pad_factory', 'dedication_ceremony', 'saraswati_mnemonics_endless_exploration'].includes(t.id))
  })
}
export const purgeableScoreLock = (t: Face) =>
  !t.facedown && !t.suppressed && !!cardHints[t.id!]?.blocksFreshScoreUntilPurge

export function scoringBlocked(x: Context, f: Face, install: boolean) {
  const id = x.v.corp.identity
  const slow = id.suppressed ? undefined : cardHints[id.id!]?.slowScorePoints
  return (
    x.m.cannotScore || deferredScore(x, f) || unsafeArcology(x, f) ||
    ((install || f.installedThisTurn) && (slow !== undefined && spec(f).points === slow || f.id === 'vulnerability_audit' ||
      x.v.rig.some(purgeableScoreLock))) ||
    (cardHints[f.id!]?.scoreTrashInstalled && onBoard(x) < (install ? 1 : 2))
  )
}

export function basicAdvanceAllowed(x: Context, target: Face) {
  return (cardHints[target.id!]?.advanceAtPoints ?? -Infinity) <= x.v.corp.points
}

export function expendableIce(x: Context, subtype: string) {
  return x.v.servers.reduce((n, s) => n + s.ice.filter(f =>
    f.rezzed && !cardHints[f.id!]?.untrashable && iceTypes(f).includes(subtype)).length, 0)
}

export function findScoringLine(x: Context, s: Server, f: Face, install: boolean): Tool | undefined {
  const { v, m } = x,
    c = v.corp
  const fromHQ = install && c.hand.some((t) => t.uid === f.uid)
  const reward = install && !fromHQ ? cardHints[f.id!]?.outsideHQBonus : undefined
  const bank = c.credits + (reward?.credits ?? 0)
  const needed = Math.max(0, left(f) - (reward?.counters ?? 0))
  const clicks = c.clicks - Number(install && v.phase !== 'choice')
  if (clicks < 0 || scoringBlocked(x, f, install)) return
  const refund = counters(f) === 0 ? incomeOnAdvance(x) : 0
  const basic = { uid: '', clicks: 0, cost: 0, amount: 0 }
  const locked = !basicAdvanceAllowed(x, f)
  const advanceCost = cardHints[f.id!]?.advanceCash ? Number(needed > 0) : Math.max(needed ? 1 : 0, needed - refund)
  if ((!locked || !needed) && clicks >= needed && bank >= advanceCost) return basic
  const target = { agenda: f, server: s, install, fromHQ, needed }
  let best = install ? undefined : advanceRefund(x, f)
  const scored = c.scored.filter(t => cardHints[t.id!]?.agendaAction)
  for (const p of [...c.hand, ...x.roots, ...scored]) {
    if (m.usedTools?.includes(p.uid)) continue
    const t = accelerator(x, p, target)
    if (!t || (best && t.cost >= best.cost)) continue
    // With only the final draws left, Apprentice also tries a paid
    // upgrade followed by one basic advance. Otherwise a full HQ can
    // discard an agenda and recover Oracle Thinktank indefinitely.
    if (x.easy) {
      const type = spec(p).type
      const finish = (p.rezzed && t.amount >= needed) || (c.deck <= 2 && t.amount + 1 >= needed)
      if (!t.amount || (type !== 'operation' && !(type === 'upgrade' && finish))) continue
    }
    // A click-granting operation still needs a click to start. Tools placing
    // counters don't earn a refund for the first basic advance.
    const steps = Math.max(0, needed - t.amount)
    if (steps && locked) continue
    const fee = Math.max(steps ? 1 : 0, steps - (t.amount ? 0 : refund))
    const bonus = steps && extraAdvance(x, p, install) ? 1 : 0
    if (t.clicks + steps <= clicks + bonus && (t.clicks >= 0 || clicks >= 1) && bank >= t.cost + fee)
      best = t
    else if (x.hard && p.id === 'flood_the_market' && t.amount && clicks >= 1 &&
             t.clicks + steps === clicks + 1) {
      // Nanomanagement is a single operation, so the discount on
      // the first double still applies to Flood the Market afterward.
      const nano = c.hand.find(o => o.id === 'nanomanagement')
      const cost = t.cost + (spec(nano)?.cost ?? 0)
      if (nano && bank >= cost + fee && (!best || cost < best.cost))
        best = { ...t, uid: nano.uid, clicks: t.clicks - 1, cost }
    }
  }
  if (!locked && x.opponent?.list && clicks >= 1 && needed - clicks >= 2 &&
      (c.hand.some(t => t.id === 'nanomanagement') || x.roots.some(t => t.id === 'bass_ch1r180g4'))) {
    const extra = buyClicks(x, needed - clicks, install, install ? s.root : undefined)
    if (extra && (!best || extra.cost < best.cost) && bank >= extra.cost + Math.max(1, needed - refund))
      best = { ...extra, clicks: -1 - extra.more.length, amount: 0 }
  }
  return best
}

// IP Enforcement installs directly from the Runner's score area. Look
// through the tag payment and bonus counter to an immediate score.
export function recoverable(x: Context, f: Face, paid = false) {
  const { v } = x
  const cost = paid ? 0 : spec(f)?.points
  const tags = v.runner.tags ?? 0
  if (cost == null || cost > tags || cost > v.corp.credits || x.roots.some(isAgenda)) return
  const remaining = tags - cost
  const corp = { ...v.corp, credits: v.corp.credits - cost }
  const runner = { ...v.runner, tags: remaining }
  const forecast = { ...x, v: { ...v, corp, runner } }
  const base = spec(f).advancement
  const requirement = base != null && cardHints[f.id!]?.advancement === 'discountPerTag' ? base - remaining : base
  if (requirement == null) return
  const target = { ...f, advancement: requirement - Number(remaining > 0), counters: undefined }
  for (const server of [defaultServer, ...v.servers.filter(s => s.root.some(t => t.id === 'the_holo_man'))]) {
    const line = findScoringLine(forecast, server, target, true)
    if (!line) continue
    const steps = Math.max(0, left(target) - line.amount)
    const refund = steps && !line.amount ? incomeOnAdvance(x) : 0
    return { agenda: f, reclaim: { cost: cost + line.cost + steps - refund, tool: line.uid } }
  }
}

type ScoringTarget = { agenda: Face; server: Server; install: boolean; fromHQ: boolean; needed: number }

function accelerator(x: Context, p: Face, target: ScoringTarget): Tool | undefined {
  const { agenda, server: s, install, fromHQ, needed } = target
  const tool = (clicks: number, amount: number, cost = 0): Tool => ({
    uid: p.uid, clicks, amount, cost: cost + (p.rezzed ? 0 : (spec(p).cost ?? 0)),
  })
  const { corp, runner } = x.v
  const hint = cardHints[p.id!]
  // Use the same public effects as the sequence search for simple
  // one-card projections. A live discount already affects an installed
  // agenda. Click locks and older-target rules need a longer schedule.
  if (hint?.localScoreDiscount)
    return s.root.includes(p) && !p.suppressed && (install || !p.rezzed)
      ? tool(0, hint.localScoreDiscount) : undefined
  if (hint?.agendaAction && corp.scored.includes(p)) {
    const effect = hint.agendaAction
    if (!counters(p, 'agenda') || p.suppressed || effect.locksAdvance) return
    if (effect.olderTarget && (install || agenda.installedThisTurn)) return
    if (effect.advance) return tool(0, effect.advance)
    const use = x.v.actions.find(a => a.card === p.uid && a.kind === 'ability')
    if (use && effect.clicks) return tool((use.clickCost ?? 1) - effect.clicks, 0)
  }
  const place = hint?.placeCounters
  if (place && !place.olderTarget || hint?.gainClicks) {
    const { action, cost, clicks } = quote(x, p)
    if (hint?.conditionalPlay && !action) return
    const earned = hint?.gainClicks === 'stolenAgendas' ? runner.scored.length : hint?.gainClicks ?? 0
    const paid = place?.amount === 'payUpToTags' ? Math.min(needed, runner.tags ?? 0) : 0
    let amount = typeof place?.amount === 'number' ? place.amount : paid
    if (place?.trashRezzed) amount = Math.min(amount, expendableIce(x, place.trashRezzed))
    if (amount || earned > clicks) return { uid: p.uid, clicks: clicks - earned, amount, cost: cost + paid }
    return
  }
  const capacity = hint?.recycleAdvance
  if (capacity) {
    // Pay one click to install from HQ. The agenda being scored cannot
    // also supply a counter, and faceup Archives cards cannot be recycled.
    const inHand = corp.hand.includes(p)
    if (inHand && !x.strategy.planFromDeck) return
    const spare = corp.hand.filter(q => q.uid !== agenda.uid && isAgenda(q)).length +
      corp.discard.filter(q => q.uid !== agenda.uid && q.facedown && isAgenda(q)).length
    return tool(Number(inHand), Math.min(capacity, spare))
  }
  switch (p.id) {
    case 'mumbad_construction_co': {
      if (!p.rezzed || p.suppressed || !counters(p) || !spec(agenda).subtypes.includes('public') ||
          install && s.root.includes(p)) return
      const basic = Math.max(0, corp.clicks - Number(install && x.v.phase !== 'choice'))
      const missing = needed - basic
      if (missing <= 0) return
      // Each live copy can pay repeatedly. Do not count a source that
      // would be overwritten by the agenda. Reprice after each transfer.
      const supply = x.roots.reduce((n, t) => t.id === p.id && t.rezzed && !t.suppressed &&
        !(install && s.root.includes(t)) ? n + counters(t) : n, 0)
      if (supply >= missing) return tool(0, missing, 2 * missing)
      return
    }
    case 'slash_and_burn_agriculture':
      // This puts two live points in Archives. Spend a second agenda
      // only when the score wins before the Runner gets a turn.
      if (x.opponent?.list && p.uid !== agenda.uid && corp.hand.includes(p) &&
          corp.points + (spec(agenda).points ?? 0) >= corp.goal)
        return tool(1, 2, 1)
      return
    case 'calibration_testing':
      return s.root.includes(p) && !p.suppressed ? tool(0, 1) : undefined
    case 'audacity': {
      const discard = corp.hand.filter(t => t !== p && t.uid !== agenda.uid)
      return discard.length >= 2 && (!discard.some(isAgenda) || corp.points + scoringPoints(x, agenda) >= corp.goal)
        ? tool(1, 2) : undefined
    }
    case 'trick_of_light':
    case 'red_planet_couriers': {
      const stock = x.v.servers.flatMap(t => [...t.root, ...t.ice]).filter(t =>
        !isAgenda(t) && !(install && s.root.includes(t) && spec(t).type === 'asset'))
      const amount = p.id === 'trick_of_light' ? Math.min(2, Math.max(0, ...stock.map(t => counters(t))))
        : stock.reduce((n, t) => n + counters(t), 0)
      return amount ? tool(p.id === 'trick_of_light' ? 1 : 3, amount) : undefined
    }
    case 'big_deal':
      return needed <= 4 ? tool(1, 4) : undefined
    case 'flood_the_market': {
      // Humanoid supplies an operation play after both installs. The
      // additional cost of a double still applies without a live discount.
      const offered = !!x.opponent?.list && x.v.focus?.id === 'humanoid_resources' && x.v.phase === 'choice'
      const discount = !corp.playedDouble && x.roots.some(t =>
        t.id === 'synchrocyclotron' && t.rezzed && !t.suppressed && !(install && s.root.includes(t)))
      return tool(2 - Number(discount) - Number(offered),
        protectedRemotes(x) + Number(install && s.ice.length > 0 && !s.root.length))
    }
    case 'the_holo_man':
      return s.root.includes(p) ? tool(1, fromHQ || x.m.installedHQ ? 2 : 3, 4) : undefined
    case 'vladisibirsk_city_grid':
      return s.root.includes(p) && counters(p) >= 2 ? tool(0, 2) : undefined
    case 'hype_machine':
      return s.root.includes(p) ? tool(0, 1) : undefined
    case 'bass_ch1r180g4':
      return x.roots.includes(p) ? tool(-1, 0) : undefined
    case 'synchrocyclotron': {
      if (p.rezzed || !x.roots.includes(p) || corp.playedDouble) return
      const flood = corp.hand.find(t => t.id === 'flood_the_market')
      if (!flood) return
      const double = accelerator(x, flood, target)!
      if (double.clicks === 2 && double.amount) return tool(1, double.amount, double.cost)
    }
  }
}

// A repeated advance can pay for one more basic advance. Count a
// single refund only if we can reach the trigger before running out
// of clicks and still pay for both the rez and all advancements.
function advanceRefund(x: Context, f: Face): Tool | undefined {
  const { v, m } = x
  const { clicks, credits } = v.corp
  const taken = m.wageActions?.advance ?? 0
  if (!x.strategy.planFromDeck || !m.wageActions || v.phase !== 'action' || left(f) !== clicks + 1 ||
      credits < left(f) || !v.actions.some(a => a.kind === 'advance' && a.card === f.uid)) return
  for (const t of x.roots) {
    const trigger = cardHints[t.id!]?.repeatClick
    if (!trigger || trigger <= taken || trigger > taken + clicks || t.suppressed) continue
    if (t.rezzed) return { uid: '', clicks: -1, cost: 0, amount: 0 }
    const rez = v.actions.find(a => a.kind === 'rez' && a.card === t.uid)
    if (!rez) continue
    const cost = rezPrice(rez, t)
    if (credits >= left(f) + cost) return { uid: t.uid, clicks: -1, cost, amount: 0 }
  }
}

// Spare clicks can earn credits for basic advances.
export function canScoreByAdvancing(x: Context, f: Face) {
  const { clicks, credits } = x.v.corp
  const needed = left(f)
  const refund = !counters(f) ? incomeOnAdvance(x) : 0
  if (scoringBlocked(x, f, false) || needed > 0 && !basicAdvanceAllowed(x, f)) return false
  if (needed > 0 && cardHints[f.id!]?.advanceCash) return clicks >= needed + Number(!credits)
  return needed <= clicks ? needed <= credits + clicks - needed + refund : !!advanceRefund(x, f)
}

// A second agenda can win immediately, or make a ready Midnight-3
// Arcology the winning score before its compulsory draws. Require basic
// advances so a shared accelerator can't target the wrong remote.
export function secondAgendaWin(x: Context, f: Face, install: boolean) {
  const { corp, actions } = x.v
  if (!x.skirmish || x.v.phase !== 'action' || left(f) + Number(install) > corp.clicks) return false
  const short = corp.goal - corp.points - (spec(f).points ?? 0)
  if (short > 0) {
    if (f.id === 'luminal_transubstantiation' || cardHints[f.id!]?.scoreTrashInstalled) return false
    const finish = x.roots.some(t => t !== f && unsafeArcology(x, t) && spec(t).points! >= short &&
      actions.some(a => a.kind === 'score' && a.card === t.uid))
    if (!finish) return false
  }
  return findScoringLine(x, defaultServer, f, install)?.uid === ''
}

// Shared by all the actions in one menu. Recomputed on the next decision.
export function scoringPosition(x: Context) {
  const { servers, active } = x.v
  const installed = x.roots.find(isAgenda)
  const location = installed && servers.find((s) => s.root.includes(installed))
  const line = installed && location && active === 'corp'
    ? findScoringLine(x, location, installed, false)
    : undefined
  const scoreNow = !!installed && canScoreByAdvancing(x, installed)
  const fullBudget = location ? serverDefense(x, location, Infinity).paid : 0
  return { installed, location, line, scoreNow, fullBudget }
}
export type ScoringPosition = ReturnType<typeof scoringPosition>

// agendaRoom spends spare install-turn clicks on credits in its forecast.
// Check the promise again on the real menu. One more optional install or
// draw can turn a single exposed night into two, even if it costs nothing.
export function scoreReserve(x: Context, position: ScoringPosition) {
  const { installed, location, line, scoreNow, fullBudget } = position
  const { v } = x, c = v.corp
  if (!x.opponent?.list || v.phase !== 'action' || v.active !== 'corp' || !c.clicks || !c.deck ||
      !installed || !location || line || scoreNow || left(installed) <= 0 || unsafeArcology(x, installed, 1)) return
  const income = startIncome(x)
  const agenda = { ...installed, installedThisTurn: undefined }
  const bank = c.credits + c.clicks - fullBudget
  const need = left(agenda)
  const actions = need - Math.min(Math.floor(need / 2), bonusAdvance(x))
  const funded = (cash: number) => {
    if (cash < 0) return false
    // Seamless Launch is priced separately from install-turn tools.
    // Each copy replaces two advances for one click and one credit.
    if (actions < need && actions <= 3 && cash + income + 3 - actions >= actions) return true
    // Spare clicks on the score turn can also earn credits. A known
    // accelerator may save both a payment and a click.
    for (let spare = 0; spare < 3; spare++) {
      const next = { ...x, m: { ...x.m, cannotScore: false, usedTools: [], mirrorActions: [] },
        v: { ...v, choices: [], corp: { ...c, clicks: 3 - spare, credits: cash + income + spare, deck: c.deck - 1 } } }
      if (findScoringLine(next, location, agenda, false)) return true
    }
    return false
  }
  return { rez: fullBudget, income, bank, funded: funded(bank), spareClick: funded(bank - 1) }
}

function optionalCost(a: Action, location: Server, agenda: Face, f?: Face) {
  switch (a.kind) {
    case 'rez':
      return f && (location.root.includes(f) || location.ice.includes(f)) ? 0 : rezPrice(a, f)
    case 'advance':
      return f === agenda ? 0 : 1
    case 'expend':
      return spec(f).cost ?? 0
    case 'trash-resource':
      return 2
    case 'play':
      return f?.id === 'public_trail' || f?.id === 'retribution' ? spec(f).cost ?? 0 : 0
    default:
      return 0
  }
}

// The last ordinary run no longer competes with a later run on the
// scoring remote. Release its ice reserve for a central stop, or on an
// earlier click when a breach would give the Runner the winning points.
function centralStop(x: Context, ice: Face) {
  const { v } = x, { run, runner, corp } = v
  const source = v.runSource?.id ?? ''
  if (run?.ice !== ice.uid || source === 'baker' || source === 'maintenance_access' ||
      cardHints[source]?.alternateAccess || cardHints[source]?.skipsCentralAccess) return
  const site = x.server(run.server)
  if (!site || remote(site) || !iceEffects(ice, site).some(e => e?.end)) return
  const bank = encounterBudget(v)
  const income = source === 'transfer_of_wealth' ? 2 * Math.min(corp.credits, 3) : 0
  const budget = { credits: bank + income, clicks: runner.clicks, hand: runner.hand.length, runCredits: 0, afterRun: 0 }
  const fee = stealFee(x)
  const risk = agendaRisk(v, site, centralAccesses(v, site), undefined, id => !!paySteal(x, budget, id, fee), x.rd)
  if (!risk?.hit || (runner.clicks && risk.win < 1)) return
  const guard = scoringDefense(x, { ...site, root: [], ice: [ice] }, corp.credits)
  if (guard.stop || guard.toll > bank ||
      (guard.clickBreak?.required && runner.clicks < guard.clickBreak.clicks)) return risk
}

export function prioritizeScore(x: Context, position: ScoringPosition, a: Action, f?: Face): Plan | undefined {
  const { installed, location, line, fullBudget } = position
  if (!installed || !location) return
  const { corp: c, runner: r } = x.v
  const money = c.credits
  // Spend surplus clicks only if the reward and the score fit this turn.
  if (a.kind === 'advance' && f === installed && left(f) <= 0 &&
      c.points + scoringPoints(x, f) < c.goal && !deferredScore(x, f)) {
    const extra = counters(f) - (spec(f).advancement ?? 0)
    const need = f.id === 'project_beale' ? 2 - (extra % 2) :
      (f.id === 'project_atlas' || f.id === 'project_vitruvius') && extra < 1 ? 1 - extra : 0
    if (need && c.clicks >= need && money >= need && x.v.actions.some(t => t.card === f.uid && t.kind === 'score'))
      return plan(41, 'Finish scoring before the Runner gets a turn.')
  }
  if (a.kind === 'advance' && f && isAgenda(f) && left(f) > 0 &&
      x.roots.some(t => t !== f && isAgenda(t)) && secondAgendaWin(x, f, false))
    return plan(39, 'Finish scoring before the Runner gets a turn.')
  // Mirrormorph's bonus action can't repeat the click source. Advance
  // first so the remaining unrestricted clicks can use the next copy.
  if (line && a.kind === 'advance' && f === installed && x.m.mirrorActions?.length === 3 &&
      x.opponent?.list && line.clicks < 0 && !line.amount &&
      !x.v.actions.some(t => t.card === line.uid && ['play', 'ability', 'rez'].includes(t.kind)))
    return plan(29, 'Advance with the extra action and use the next accelerator to finish the score.')
  if (line?.uid && a.card === line.uid && (f?.id === 'slash_and_burn_agriculture' ? a.kind === 'expend' :
      ['play', 'ability', 'rez'].includes(a.kind))) {
    // Keep the scoring remote and other assets intact during setup.
    if (a.kind === 'play' && f && spec(f).type === 'asset' && a.server !== 'new') return skip
    // Payouts, bonus clicks and the mandatory draw can make this tool redundant.
    if (a.kind === 'rez' && x.v.window === 'start-window' && line.clicks !== 0) return skip
    return plan(29, 'Use this accelerator to finish the agenda before the Runner has another turn.')
  }
  // Public Trail is offered only after a successful run. If the agenda
  // will score now, its ice no longer needs a reserve. Prefer the tag
  // before the score, unless the points already win the game.
  if (
    x.hard && line && a.kind === 'play' && f?.id === 'public_trail' &&
    installed.id === 'orbital_superiority' && !r.tags &&
    c.points + (spec(installed).points ?? 0) < c.goal &&
    left(installed) < c.clicks && money >= 4 + Math.max(0, left(installed))
  )
    return plan(42, 'Give a tag before scoring Orbital Superiority, or make the Runner pay eight credits.')
  // An off-server defense can protect this agenda after the last ice.
  // The on-demand policy still checks that the effect is actually useful.
  if (a.kind === 'rez' && x.v.window === 'approach-server' && x.v.run?.server === location.id) return
  const cost = optionalCost(a, location, installed, f) -
    (a.kind === 'rez' && f ? immediateIncome(x, f) : 0)
  const short = cost > 0 && money - cost < fullBudget
  const stop = short && x.opponent?.list && a.kind === 'rez' && f ? centralStop(x, f) : undefined
  if (short && !stop) return skip
  if (x.opponent?.list && a.kind === 'rez' && cost > 0) {
    let start = x
    if (x.v.active === 'runner' && x.v.phase === 'approach-ice') {
      // The Runner can bait a rez after the remote already stopped them.
      // Let a low-risk breach go if paying would expose the agenda for
      // a second turn. Don't assume a redirect will hit the approached pile.
      const target = x.server(x.v.run?.server)
      const source = x.v.runSource?.id
      const wins = c.points + scoringPoints(x, installed) >= c.goal
      if (!wins && r.clicks && c.deck > 2 * (c.goal - c.points)) return
      if (!target || target.id === location.id || source === 'baker' ||
          cardHints[source ?? '']?.alternateAccess || (stop?.win ?? x.strategy.breach(target)?.win ?? 1) >= 0.1) return
      start = { ...x, v: { ...x.v, active: 'corp', phase: 'start-window', corp: { ...c, clicks: 3 } } }
    } else if (x.v.active !== 'corp' || x.v.phase !== 'start-window') return
    // Compare both banks after pending income. Even an uniced agenda
    // has a budget when all three clicks are needed for advancement.
    const cash = money + startIncome(start)
    const scores = (credits: number) => canScoreByAdvancing({ ...start,
      v: { ...start.v, corp: { ...start.v.corp, credits } } }, installed)
    if (scores(cash) && !scores(cash - cost)) return skip
  }
}

export const plausibleDecoy = (s: Server) =>
  remote(s) &&
  !s.ice.length &&
  s.root.length === 1 &&
  !s.root[0].rezzed &&
  !counters(s.root[0]) &&
  !!s.root[0].installedThisTurn
// An old server might already have been checked. Only new, unadvanced
// facedown root cards count as interchangeable decoys.
export function canConcealAgenda(x: Context) {
  const { v, m } = x,
    c = v.corp,
    r = v.runner
  if (!x.hard || !m.corpStyle?.swarm || m.bluffFailed) return false
  if (m.disguised) return true
  // Prefer an imminent fast score or flatline to a coin flip. Against a
  // Runner checking multiple remotes, wait for pressure on their clicks.
  if (
    has(x.roots, 'the_holo_man') ||
    has(c.hand, 'the_holo_man') ||
    (m.corpStyle.lethal &&
      (has(c.hand, 'end_of_the_line') ||
        has(c.hand, 'oppo_research') ||
        has(x.roots, 'moon_pool') ||
        has(c.hand, 'moon_pool')))
  )
    return false
  const alert = (v.events?.filter(e => e.kind === 'successfulRun' && e.remote).length ?? 0) >= 2
  if (alert && r.hand.length >= 2 && !r.tags && !has(c.scored, 'false_lead')) return false
  const other = c.hand.filter(
    (f) => spec(f).type === 'asset' && (!spec(f).unique || !has(x.roots, f.id!)),
  ).length
  return (
    v.servers.filter(plausibleDecoy).length + Math.min(c.clicks - 1, other) >= 2 &&
    c.hand.some(
      (a) => isAgenda(a) && left(a) <= 3 + bonusAdvance(x) && (spec(a).points ?? 0) + r.points < r.goal,
    )
  )
}

// A flooded Corp can offer a nonwinning steal to tax the Runner. The
// caller still checks that rezzing the ice leaves a funded score.
function relieveHQ(x: Context, f: Face, tax: number, reserve: number, advances: number) {
  const { corp: c, runner: r } = x.v
  if (!x.opponent?.list || !c.hand.includes(f) || r.points + stealValue(f.id!) >= r.goal) return false
  const agendas = c.hand.filter(isAgenda).length
  if (agendas >= 3 && !x.roots.some(isAgenda) && c.credits >= 10 && tax >= 4 &&
      (!advances || tax >= 6 || r.credits <= tax + 1)) return true
  // With less pressure, only start a long agenda if the Runner has
  // a cheaper attack on HQ. Potential events never add actual accesses.
  const hq = x.server('hq')
  // When every HQ access already takes an agenda, threaten a score
  // with the smallest prize if the remote is at least as hard to reach.
  if (hq && agendas >= c.handSize && agendas === c.hand.length && tax >= 3 &&
      !x.roots.some(isAgenda) && !c.hand.some(t => stealValue(t.id!) < stealValue(f.id!))) {
    const central = scoringDefense(x, hq, reserve)
    if (!central.stop && central.tax <= tax) return true
  }
  if (agendas < 2 || advances < 2 || !hq || tax < Math.max(3, r.credits + 1)) return false
  const risk = x.strategy.breach(hq)
  if (!risk || risk.hit + x.strategy.repeatHQ * agendas / c.hand.length < 0.5) return false
  const central = serverDefense(x, hq, reserve)
  return !central.stop && central.tax <= r.credits + 2 && central.tax < tax
}

export function overadvancePoints(f: Face, total: number) {
  const batch = cardHints[f.id!]?.overadvancePoints
  return batch ? Math.floor(Math.max(0, total - (spec(f).advancement ?? 0)) / batch) : 0
}

export function scoringPoints(x: Context, f: Face) {
  const limit = cardHints[f.id!]?.drawForAgenda
  const bonus = !!limit && x.v.corp.hand.some(t => t.uid !== f.uid && isAgenda(t) && (spec(t).points ?? 0) <= limit)
  const tag = x.v.runner.tags ? cardHints[f.id!]?.taggedScoreBonus ?? 0 : 0
  return (spec(f).points ?? 0) + Number(bonus) + tag + overadvancePoints(f, counters(f))
}

// Tie-break similarly priced agendas using today's board. A possible
// future click or one-use access denial is never a guaranteed resource.
export function scoreReward(x: Context, f: Face) {
  const h = cardHints[f.id!]
  const { corp: c, runner: r } = x.v
  let value = agendaTargets(x, f)
  if (h?.scoreIncome) {
    const { rezzedSubtype, credits } = h.scoreIncome
    for (const site of x.v.servers) for (const ice of site.ice)
      if (ice.rezzed && iceTypes(ice).includes(rezzedSubtype)) value += credits
  }
  if (h?.scoreDrainGrip) value += Math.min(r.credits, r.hand.length) - 2 * h.scoreDrainGrip.badPub
  if (h?.scoreHandSize) value += (r.tags ? h.scoreHandSize.corpTagged : 0) - h.scoreHandSize.runner
  if (h?.scoreInstallsIce) {
    const ice = { uid: f.uid, id: h.scoreInstallsIce, rezzed: true }
    value += iceThreat(x, ice, defaultServer) / 2 - 1
  }
  if (h?.denyCentralSteal && c.credits >= h.denyCentralSteal) value--
  const variety = !c.identity.suppressed && cardHints[c.identity.id!]?.distinctScoreReward &&
    !c.scored.some(t => spec(t).title === spec(f).title) ? 0.25 : 0
  return Math.max(-0.45, Math.min(0.45, value / 10)) + variety
}

// Count damage before prevention. A score can finish the game below the
// point goal. Leave the accelerator and basic advances fully funded first.
export function lethalScore(x: Context, f: Face, budget: number) {
  if (flatlineBlocked(x.v)) return false
  if (!x.hard || !x.strategy.shared) return false
  const r = x.v.runner
  const hints = cardHints[f.id!]
  let spare = onBoard(x) - Number(x.roots.some(t => t.uid === f.uid))
  if (hints?.scoreTrashInstalled && !spare) return false
  let damage = hints?.scoreTrashInstalled && !x.opponent?.list ? 0 : printedScoreDamage(x.v, f.id!)
  if (baseDesign(x.v.corp.identity.id!) === 'jinteki_personal_evolution' && !x.v.corp.identity.suppressed) damage++
  if (!x.m.success) {
    let smallest = Infinity
    for (const asset of x.roots) {
      const amount = firstAgendaDamage(asset)
      if (!amount) continue
      const cost = asset.rezzed ? 0 : spec(asset).cost ?? 0
      if (cost > budget) continue
      budget -= cost
      damage += amount
      spare--
      smallest = Math.min(smallest, amount)
    }
    if (hints?.scoreTrashInstalled && !spare) damage -= smallest
  }
  return damage > r.hand.length
}

// Damage can lower a variable advancement requirement or put a scoring
// trigger in range. Reprice the score after spending the tag, card and click.
export function winsAfterHit(x: Context, op: Face, hit: number, paid: boolean) {
  const { corp: c, runner: r } = x.v
  const clicks = c.clicks - Number(!paid)
  const credits = c.credits - (paid ? 0 : spec(op).cost ?? 0)
  if (clicks < 0 || credits < 0) return false
  const spent = Number(!!cardHints[op.id!]?.tagDamage?.spendsTag)
  const runner = { ...r, tags: (r.tags ?? 0) - spent, hand: r.hand.slice(hit) }
  const installed = x.roots.find(isAgenda)
  const site = installed ? x.v.servers.find(s => s.root.includes(installed))! : defaultServer
  const corp = { ...c, credits, clicks, hand: c.hand.filter(f => f.uid !== op.uid) }
  const after = { ...x, v: { ...x.v, phase: 'action' as const, corp, runner } }
  return (installed ? [installed] : corp.hand).some(f => {
    if (!isAgenda(f)) return false
    const rule = cardHints[f.id!]?.advancement
    const cheaper = rule === 'grip'
    const pointsWin = c.points + scoringPoints(after, f) >= c.goal
    // Don't spend an operation before a point win that needs no damage.
    if (pointsWin && !cheaper) return false
    const target = cheaper ? { ...f, advancement: Math.max(0, (f.advancement ?? r.hand.length) - hit) }
      : rule === 'discountPerTag' && spent ? { ...f, advancement: (f.advancement ?? 0) + spent } : f
    const line = findScoringLine(after, site, target, !installed)
    if (!line) return false
    const budget = credits - line.cost - Math.max(0, left(target) - line.amount)
    return pointsWin || lethalScore(after, target, budget)
  })
}

// Between similarly valuable scores, prefer removing the winning steal.
// The bonus stays smaller than the value of one more point.
function saferScore(x: Context, f: Face, points: number, credits: number) {
  const c = x.v.corp
  if (!x.opponent?.list || !c.hand.includes(f) || !c.hand.some(t => t.id !== f.id && isAgenda(t))) return 0
  const corp = { ...c, hand: c.hand.filter(t => t !== f), scored: c.scored.concat(f), credits, points: c.points + points }
  return 0.1 * (centralDanger(x) - centralDanger({ ...x, v: { ...x.v, corp } }))
}

// A two-turn score uses one mandatory draw. Starting another usually
// takes two more. Leave one draw for a delay. Use printed points so
// two scores don't count the same Kingmaking or Regenesis bonus twice.
function lastScoringWindow(x: Context, f: Face) {
  const c = x.v.corp
  const need = c.goal - c.points
  // Save Arcology's compulsory draw for the score that ends the game.
  if (c.deck <= 2 || c.deck > 2 * need || f.id === 'midnight_3_arcology') return false
  const value = (t: Face) => spec(t).points ?? 0
  const points = c.hand.filter(isAgenda).map(value).sort((a, b) => b - a)
  let total = 0
  for (let i = 0; i < points.length; i++) {
    total += points[i]
    // The chosen card must fit in a shortest sequence from HQ.
    if (total >= need)
      return c.deck <= 2 * (i + 1) && total - points[i] + value(f) >= need
  }
  return false
}

export function agendaRoom(x: Context, s: Server, f: Face) {
  const c = x.v.corp
  const needed = left(f)
  const line = findScoringLine(x, s, f, true)
  if (line) {
    const points = scoringPoints(x, f)
    const budget = c.credits - line.cost - Math.max(0, needed - line.amount)
    if (c.points + points < c.goal && lethalScore(x, f, budget))
      return plan(36, 'Score for enough damage to exhaust the Runner’s grip.')
    // A recycling accelerator can take the other agendas out of HQ too.
    const recycle = cardHints[x.face(line.uid)?.id ?? '']?.recycleAdvance
    // A click refunded on score can pay for a second double. Its
    // discount applies only to the first operation of that subtype.
    const refund = x.opponent?.list && f.id === 'melies_city_luxury_line' &&
      has(c.hand, 'flood_the_market') && c.hand.some(t => t !== f && isAgenda(t)) ? 0.4 : 0
    const priority = points + c.points >= c.goal ? 12 : recycle ? 0 : refund + saferScore(x, f, points, budget)
    return plan(27 + points + priority + scoreReward(x, f), 'Install, advance and score in one turn.')
  }
  return stageAgenda(x, s, f)
}

// The same staging test is used when considering a facedown decoy.
// A fast score creates no intervening window for the Runner to check.
export function stageAgenda(x: Context, s: Server, f: Face) {
  const { corp: c, runner: r } = x.v
  const needed = left(f)
  if (unsafeArcology(x, f, 1)) return skip
  const compare = x.opponent?.list && x.v.phase === 'action' && c.hand.includes(f)
  // A faceup agenda which needs several protected turns cannot bluff.
  // One that scores for free at turn start needs no credit reserve.
  if (!basicAdvanceAllowed(x, f) || cardHints[f.id!]?.scoreAtTurnStart) {
    const wall = scoringDefense(x, s, c.credits)
    if (wall.stop) return plan(12, 'Score here while ice protects the remote.')
    if (!basicAdvanceAllowed(x, f)) return skip
  }
  if (!s.ice.length && !s.root.length) {
    if (
      !x.m.disableBluff &&
      canConcealAgenda(x) &&
      needed <= 3 + bonusAdvance(x) &&
      (spec(f).points ?? 0) + r.points < r.goal
    ) {
      const n = x.v.servers.filter(plausibleDecoy).length
      if (n >= (x.m.bluffSlot ?? 2) &&
          (!compare || installDanger(x, s, f, c.credits) - centralDanger(x) < 0.2))
        return plan(
          11,
          'Conceal the unadvanced agenda among new facedown assets. Score before a second round of runs.',
        )
    }
    return skip
  }
  const now = Math.max(0, needed - 3 - (x.easy ? 0 : bonusAdvance(x)))
  // Leave no more work than can be finished next turn. If that
  // requires an advance now, reserve the promised credits first.
  const spareClicks = c.clicks - Number(x.v.phase !== 'choice') - now
  if (spareClicks < 0) {
    // Fixed six-counter agendas need two full turns of advances. Install
    // on the last click so the first run window reveals no counters. Hold
    // all six credits aside and require ice the current rig cannot pass.
    if (needed === 6 && spec(f).advancement === 6 && f.id !== 'regulatory_capture' &&
        c.clicks === 1 && c.credits >= 6 && c.deck >= 2 && s.ice.length &&
        x.v.phase === 'action' && !x.roots.some(isAgenda)) {
      const wall = scoringDefense(x, s, c.credits - 6)
      if (wall.stop) return plan(8 + Math.min(10, wall.tax) * 0.1, 'Score here while ice protects the remote.')
    }
    return skip
  }
  const income = now && !counters(f) ? incomeOnAdvance(x) : 0
  const reserve = Math.max(0, c.credits - now + income)
  const guard = scoringDefense(x, s, reserve)
  if (!s.ice.length) return skip
  // A Runner who stole here may check even a concealed install. Price
  // this agenda against today's rig. A spent tool or a steal fee can
  // reopen the room. Keep deliberate sacrifices and late races available.
  const repeat = compare && x.m.lostRooms?.includes(s.id) && c.deck > 2 * (c.goal - c.points) &&
    revealRisk(x, s, f, guard, reserve, now) >= 0.99 && centralExposure(x, 'hq').win < 0.5
  if (guard.tax < 1.3 || repeat) return followUp(x, s, f, guard, reserve, now) ?? skip
  if (!guard.stop && blocksByClicks(x, s, f, reserve)) guard.stop = true
  const mission = x.v.mission?.id
  const late = mission === 'seal' && x.v.turn >= goal.sealTurns - 3
  const minTax = late ? 2 : x.hard ? Math.min(r.credits + 4, fortress(x) ? 19 : 13) : x.easy ? 1.3 : 5
  // R&D running out can justify taking a calculated risk, never
  // offering a free steal. Wait to draw or finance another layer.
  // NBN's tax ice may never stop a funded Runner. Leave time for
  // several scoring attempts if NBN still needs several points.
  const drawReserve = 6 + (x.strategy.nbnScoring ? 3 * (c.goal - c.points) : 0)
  // A thin HQ can lose multiple agendas on one breach. With a funded
  // remote, move one out now so the Runner has to attack two servers.
  const split = x.strategy.aggressiveRace && !x.roots.some(isAgenda) && c.hand.filter(isAgenda).length >= 2 &&
    c.hand.length <= (x.strategy.multiHQ ? 5 : 3) && guard.tax >= 2 &&
    serverDefense(x, x.server('hq')!, reserve).tax < r.credits
  // Once the opening is over, a funded remote can draw the Runner
  // away from a profitable central even if they can get in.
  const contest = x.strategy.aggressiveRace && x.v.turn >= 4 && guard.tax >= 4 && !fortress(x) &&
    (r.credits <= guard.tax + 3 || c.hand.filter(isAgenda).length >= 3)
  const loses = !!x.opponent?.list && r.points + stealValue(f.id!) >= r.goal && winningContest(x, s, f, guard, reserve)
  const deadline = compare && !spareClicks && lastScoringWindow(x, f)
  // The economic payoff from forcing a run disappears on a winning
  // steal. Wait for another layer while we can still afford to wait.
  if (loses && c.deck > 2 && !deadline) return skip
  const narrow = !guard.stop && guard.tax < minTax && c.deck >= drawReserve && !split && !contest
  const press = narrow && !relieveHQ(x, f, guard.tax, reserve, now)
  if (x.hard && !c.credits && now) return skip
  let score = (x.easy ? 5.7 : x.hard ? (fortress(x) ? 12 : 10) : 7.7) + scoreReward(x, f)
  score += Math.min(12, guard.tax) * 0.13
  if (x.hard) {
    if (f.id === 'regenesis') score += archivePrize(x)
    const later = needed - now
    const nextActions = Math.max(Math.ceil(later / 2), later - bonusAdvance(x))
    // A spare click can earn one credit. The first basic advance pays
    // its refund only once and requires a credit up front. A card that
    // arrived with counters cannot earn a fresh-card refund.
    const spare = spareClicks + 3 - nextActions
    const bank = reserve - guard.paid + spare
    const refund = !now && !counters(f) && bank > 0 && later > 0 ? incomeOnAdvance(x) : 0
    if (bank + refund < nextActions) {
      if (narrow || (deadline && loses)) return skip
      // Passing twice gives the Runner another attack. Wait for income
      // unless holding the agenda in HQ is itself dangerous.
      if (x.opponent?.list && x.v.phase === 'action' && !split && !contest &&
          c.deck >= drawReserve && c.hand.filter(isAgenda).length < 3) {
        const hq = x.server('hq')
        const risk = hq && x.strategy.breach(hq)
        if (!hq || !risk || (!risk.win && risk.hit < 0.5) || scoringDefense(x, hq, c.credits).stop)
          return skip
      }
      score -= 3.2
    }
    // The Runner may take this agenda and finish on a central in the
    // same turn. Account for the next advance and the thinner hand.
    // When the deck is nearly gone, the Corp still has to race.
    const relief = compare ? centralDanger(x) - installDanger(x, s, f, reserve, now) : 0
    const unsafe = loses || relief <= -0.2
    if (press && !unsafe) {
      const points = scoringPoints(x, f) + (f.id === 'regenesis' ? archivePrize(x) : 0)
      const race = centralRace(x, s, f, guard, reserve, points, relief)
      if (race) return race
      const follow = followUp(x, s, f, guard, reserve, now)
      if (follow) return follow
    }
    // Keep safer scores and useful defenses ahead of this fallback.
    // Even at the deadline, require a funded score next turn.
    if (deadline && (unsafe || press) && bank + refund >= nextActions)
      return plan(6 + Math.min(12, guard.tax) * 0.13 + scoringPoints(x, f) * 0.6 - Number(loses),
        'Start scoring the agendas in HQ before mandatory draws empty R&D.')
    if (c.deck > 2 && relief <= -0.2) return skip
    if (!press && !loses) score += relief
    score += f.id === 'offworld_office' && c.credits < 10 ? 1 : (spec(f).points ?? 0) * 0.45
    if (c.points + (spec(f)?.points ?? 0) >= c.goal) score += 1.4
    // At match point more printed points do nothing for us, but a
    // bigger steal can put the Runner in range of winning on R&D.
    if (compare && !unsafe && !press && !guard.stop && c.points + scoringPoints(x, f) >= c.goal &&
        c.hand.some(t => t !== f && isAgenda(t) && stealValue(t.id!) > stealValue(f.id!) &&
          c.points + scoringPoints(x, t) >= c.goal)) {
      const follow = followUp(x, s, f, guard, reserve, now)
      if (follow) return plan(score + 1, follow.reason)
    }
    // When the last draws force a race, prefer a score that wins for
    // us and leaves another turn if the Runner gets in.
    if (loses) score -= 2
  }
  // Use idle clicks for pressure. A real score, useful ice or productive
  // income beats trading an agenda for a few clicks of setup.
  if (press) return forceContest(x, s, f, guard, reserve, now)
    ? plan(3.6 + Math.min(guard.toll, 9) * 0.12 - now * 0.2,
      'Force a costly contest before the Runner can finish setting up.') : skip
  if (narrow) return plan(score, 'Relieve pressure on HQ and make the Runner pay to contest the score.')
  if (split) return plan(Math.max(12, score), 'Spread the agendas across HQ and a defended scoring remote.')
  return plan(score, 'Keep the remote funded and finish this agenda on your next turn.')
}
