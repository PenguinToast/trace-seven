import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { iceEffects, openIce, planBreak } from '../encounters.ts'
import { forcedPsiLoss } from '../psiDanger.ts'
import { advancedDamage } from '../iceConditions.ts'
import { flatlineBlocked, meatShield } from '../historicalDamage.ts'
import { afterRunIncome, publicRunCredits } from '../runEconomy.ts'
import { counters, has, isAgenda, plan, type Plan, remote, stealValue, threat } from '../shared.ts'
import { accessWidth } from './closing.ts'
import { trashQuote } from './accessResult.ts'
import { endDamage, runBoundary } from './boundary.ts'
import { launch } from './passage.ts'
import { centralPrizes } from './prizes.ts'
import { ambushBuffer, bypassCount, canRecover, centralRisk, encounterBudget, exposedAgenda, installedTrashDamage, paySteal, possibleStealThreat,
  runShield, stealFee, type StealBudget, successDraw, successHitRisk } from './targets.ts'

// A redirect or a trashed program can invalidate the original route.
// On a repeat encounter broken and fired subroutines refresh.
function lethalEncounter(x: Context, s: Server, ice: Face, grip: number, cash: number) {
  if (!ice.rezzed || !ice.id || ice.suppressed) return false
  const fresh = { ...ice, subs: ice.subs?.map(sub => ({ ...sub, fired: false, broken: false })) }
  grip -= advancedDamage(fresh)
  if (grip < 0) return true
  const pass = openIce(x, fresh, s, x.v.runner.clicks, cash)
  if (!pass) {
    const extra = x.v.corp.scored.reduce((n, t) => n + (t.suppressed ? 0 : cardHints[t.id!]?.netOnCore ?? 0), 0)
    if (!extra || !iceEffects(fresh, s, x.v).some(fx => fx?.core && (fx.damage ?? 1) + extra > grip)) return false
  } else if (pass.damage - (pass.damageToll ?? 0) <= grip) return false
  if (ice.id === 'attini' && pass && threat(x.v) < 3 && grip + cash >= pass.damage) return false
  return planBreak(x, fresh, s, x.m.runCard, undefined, { credits: cash }).cost > cash
}

// Before conceding a run to a possible *later* response, check its upside.
// Bound the points from unknown slots by the list minus all located copies.
// HQ can sample any held card. R&D must spend accesses on its known prefix.
function possibleWin(x: Context, s: Server, via: string, budget: StealBudget) {
  const { opponent, v: { corp, runner } } = x
  const hint = cardHints[via]
  if (hint?.skipsCentralAccess || via === 'maintenance_access') return false
  const need = runner.goal - runner.points
  if ((centralPrizes(x, s, via, budget)?.prize ?? 0) >= need) return true
  const pile = hint?.alternateAccess?.breach ?? s.id, archives = pile === 'archives'
  const held = opponent?.held ?? [], top = x.rd ?? []
  const width = archives ? corp.discard.length : remote(s) ? 1 :
    Math.min(accessWidth(x, s, via, budget), pile === 'hq' ? corp.hand.length : corp.deck)
  const known = pile === 'hq' ? held : pile === 'rd' ? top.slice(0, width).filter(Boolean) :
    (archives ? corp.discard : s.root.filter(isAgenda)).flatMap(f => f.id ? [f.id] : [])
  const slots = Math.min(width, (pile === 'hq' ? corp.hand.length : width) - known.length)
  if (pile !== 'hq' && !slots) return false
  const fee = stealFee(x)
  const value = (id: string) => cards[id].type === 'agenda' && paySteal(x, budget, id, fee)
    ? stealValue(id, archives) : 0
  const unseen: number[] = []
  for (const id in opponent?.list) {
    const points = value(id)
    if (!points) continue
    const copies = opponent.possible(id) - held.filter(t => t === id).length - top.filter(t => t === id).length
    for (let i = 0; i < Math.min(copies, slots); i++) unseen.push(points)
  }
  const high = (a: number, b: number) => b - a
  const count = fee ? Math.min(width, Math.floor((budget.credits + budget.runCredits) / fee)) : width
  return known.map(value).concat(unseen.sort(high).slice(0, slots)).sort(high).slice(0, count)
    .reduce((n, points) => n + points, 0) >= need
}

// Damage when a successful run ends comes before the next click. Even
// after another successful run, jacking out here can still avoid it.
function lethalSuccess(x: Context, s: Server, hand: number, via: string) {
  const { v } = x
  if (!v.runner.tags || endDamage(x, '') <= hand || flatlineBlocked(v)) return false
  const run = launch(x, s, via)
  if (!run) return false
  const arrivals = runBoundary(run).filter(b => b.kind === 'access' || b.kind === 'reward')
  return arrivals.length > 0 && arrivals.every(b => {
    const budget = { ...b.budget, hand: b.budget.hand + hand - v.runner.hand.length }
    const short = endDamage(b.x, '') - meatShield(b.x.v) - budget.hand
    if (short <= 0) return false
    if (b.kind !== 'access' || v.run?.noAccess) return true
    const site = b.x.server(cardHints[via]?.alternateAccess?.breach ?? s.id)!
    const needed = v.runner.goal - v.runner.points
    // The usual R&D quote can include a second run. Only the current
    // breach can win before this damage.
    const now = site.id === 'rd' && b.x.rd
      ? { ...b.x, rd: b.x.rd.slice(0, accessWidth(b.x, s, via, budget, true)) } : b.x
    if (!v.run?.noSteal && (centralPrizes(now, s, via, budget)?.prize ?? 0) >= needed) return false
    for (const root of site.root) {
      const f = root.id ? root : { ...root, id: root.seenId }
      if (!v.run?.noSteal && isAgenda(f) && (exposedAgenda(b.x, site, f, budget)?.prize ?? 0) >= needed) return false
      const hit = f.rezzed && !f.suppressed && cardHints[f.id!]?.taggedSuccessMeat
      if (hit) {
        const trash = trashQuote(b.x, f, budget)
        if (trash && hit >= short + installedTrashDamage(b.x) + trash.gripCost) return false
      }
    }
    return true
  })
}

function reconsiderRun(x: Context, s: Server, hand: number, ahead: number): Plan | undefined {
  const { v, m } = x, { runner: r, corp: c, run } = v
  const via = v.runSource?.id ?? m.runCard ?? ''
  const shield = v.rig.reduce((n, f) => n + (f.id === 'airbladex_jsrf_ed' ? counters(f, 'power') : 0), 0)
  const cash = encounterBudget(v)
  if (ahead) {
    const ice = s.ice[ahead - 1]
    if (ice && s.ice.length - ahead >= bypassCount(v, via) &&
        lethalEncounter(x, s, ice, hand + shield, cash))
      return plan(15, 'Jack out before the next ice deals more damage than you can survive.')
    return
  }
  if (lethalSuccess(x, s, hand, via))
    return plan(30, 'Jack out and rebuild before a successful run enables lethal damage.')
  const bonus = via === 'bahia_bands' ? 2 : Number(via === 'jailbreak')
  const drawn = Math.min(r.deck, bonus + successDraw(x))
  const grip = hand + drawn
  const income = via === 'red_team' ? 3 : cardHints[via]?.runIncome?.success ?? 0
  const credits = r.credits + income + afterRunIncome(via, s)
  const agenda = s.root.find(isAgenda)
  if (agenda && r.points + stealValue(agenda.id!) >= r.goal) return
  if (has(s.root, 'ganked') && s.ice.some(ice => lethalEncounter(x, s, ice, grip + shield, cash + income)))
    return plan(15, 'Jack out before the upgrade forces another lethal encounter.')
  // Abandoning a second run cannot undo an earlier success. A steal
  // can still activate a response that was previously off.
  const level = threat(v)
  const remotePrize = remote(s) && (agenda || s.root.some(f => !f.id))
  const next = agenda ? Math.max(level, r.points + stealValue(agenda.id!))
    : remotePrize ? possibleStealThreat(x) : level
  if ((m.success && next === level) || !successHitRisk(x, grip, credits, next) ||
      canRecover(x, grip, credits, r.clicks, r.deck - drawn, next)) return
  // Don't concede match point or pass up an immediate win.
  if (remotePrize && c.points + 3 >= c.goal) return
  if ((!remote(s) || remotePrize) && possibleWin(x, s, via, {
    hand: grip, credits: r.credits + income, clicks: r.clicks,
    runCredits: run!.credits ?? 0, afterRun: afterRunIncome(via, s),
  })) return
  return plan(15, 'Jack out and rebuild before a successful run enables lethal damage.')
}

// Project the same exit decision before paying an optional damage toll.
export function escapeRun(x: Context, s: Server, hand: number, ahead: number) {
  const { runner: r, run } = x.v
  const onExit = x.v.corp.scored.reduce((n, t) => n + (t.suppressed ? 0 : cardHints[t.id!]?.jackDamage ?? 0), 0)
  if (onExit && hand + runShield(x) < onExit && !flatlineBlocked(x.v)) return
  const next = s.ice[ahead - 1], event = x.v.runSource?.id ?? x.m.runCard ?? ''
  if (next && s.ice.length - ahead >= bypassCount(x.v, event) &&
      cardHints[next.id!]?.psi === 'forceEncounter') {
    const funds = (run?.noSpend ? 0 : r.credits) + (run?.credits ?? 0) +
      publicRunCredits(x.v, s) - (x.v.corp.badPub ?? 0)
    if (forcedPsiLoss(x, s, next, funds, x.v.corp.credits, hand, r.clicks, event))
      return plan(50, 'Jack out before the next ice deals more damage than you can survive.')
  }
  const escape = x.opponent?.list && reconsiderRun(x, s, hand, ahead)
  if (escape) return escape
  const buffer = hand + runShield(x) + successDraw(x)
  const via = x.m.runCard ?? ''
  const risk = centralRisk(x, s, hand, via)
  if (buffer < ambushBuffer(x, s) || risk === 'steal' || (x.opponent?.list && risk === 'access')) {
    const budget = { hand: buffer, credits: r.credits, clicks: r.clicks, runCredits: run?.credits ?? 0, afterRun: 0 }
    // Past the last ice, a single unknown card could be the winning
    // steal or a lethal ambush. A known miss doesn't justify the risk.
    if (!ahead && risk === 'access' && x.opponent?.list && accessWidth(x, s, via, budget) === 1 &&
        possibleWin(x, s, via, budget)) return
    const line = centralPrizes(x, s, via, budget)
    if (r.points + (line?.prize ?? 0) < r.goal)
      return plan(15, 'After passing the ice, you have too few cards to survive a possible ambush or agenda.')
  }
}
