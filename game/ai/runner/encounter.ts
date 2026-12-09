import { cardHints } from '../../registry.ts'
import { breakPool } from '../breakDiscounts.ts'
import type { Action, Face, View } from '../../types.ts'
import type { Context } from '../context.ts'
import { arissanaCost, breakCost, classes, encounterInstallCost, hostedBreakerCost, livePotSubs, planBreak, price, remaining, simulchipCost, subDanger, supports } from '../encounters.ts'
import { ambushBuffer, centralRisk, facingBangun, runFunding, runShield, successDraw } from './targets.ts'
import { centralPrizes } from './prizes.ts'
import { counters, has, plan, type Plan, remote, skip, strength } from '../shared.ts'

function partialBreak(a: Action, breaker: Face, ice: Face) {
  return a.breakCount !== undefined || (a.dynamic === 'pump' && strength(breaker) < strength(ice))
}

function endsRun(s: NonNullable<Face['subs']>[number]) {
  return !s.broken && !s.fired && !!s.subEffect?.end
}

export function duringRun(x: Context, a: Action, f?: Face): Plan {
  const { v, hard } = x
  const r = v.runner, hand = r.hand.length, id = f?.id ?? ''
  if (!v.run) return skip
  if (a.kind === 'jack-out' && (hard || facingBangun(v))) {
    const s = x.server(v.run.server)
    const buffer = hand + runShield(x) + successDraw(x)
    if (s && (buffer < ambushBuffer(x, s) || centralRisk(x, s, hand, x.m.runCard ?? '') === 'steal')) {
      const line = centralPrizes(x, s, x.m.runCard ?? '', {
        hand: buffer, credits: r.credits, clicks: r.clicks, runCredits: v.run.credits ?? 0, afterRun: 0,
      })
      if (r.points + (line?.prize ?? 0) < r.goal)
        return plan(15, 'After passing the ice, you have too few cards to survive a possible ambush or agenda.')
    }
    if (hard && v.heist?.job === 'hq' && v.heist.systems?.probe?.live && s && !remote(s) &&
        !x.m.runCard && r.credits < 4 && r.clicks && r.points < 5)
      return plan(15, 'Jack out to collect Ghost Probe and fund a second attack.')
  }
  const blocker = x.face(v.run.ice)
  if (hard && blocker && f) {
    const site = x.server(v.run.server)
    const rule = cardHints[id]?.discount
    // Spend only tools reserved for this layer. If a discount requires
    // a prior break, make a single paid break before the automatic full one.
    if (site && (rule || v.rig.some(t => cardHints[t.id!]?.discount?.afterBreak))) {
      const pool = breakPool(x)
      const credits = optionsBudget(v)
      const quote = planBreak(x, blocker, site, x.m.runCard, pool, { credits })
      if (rule && quote.cost <= credits) {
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
  if (hard && blocker.id === 'envelopment' && supports(id, blocker) && classes[id]) {
    // Leave the final self-trash subroutine intact.
    if (!blocker.subs?.some(endsRun)) return skip
    if (a.dynamic === 'auto-pump-and-break') return skip
    if (partialBreak(a, f, blocker) && r.credits + (v.run.credits ?? 0) >= breakCost(x, f, blocker))
      return plan(12, 'Break only the subroutines that end the run. Let this ice trash itself.')
  }
  if (a.dynamic === 'auto-pump-and-break') {
    return plan(
      14 - 0.3 * (a.creditCost ?? 4) - (id === 'mayfly' ? 2 : 0),
      'Break the remaining subroutines before they fire.',
    )
  }
  if (
    blocker.id === 'afshar' &&
    supports(id, blocker) &&
    a.kind === 'ability' &&
    blocker.subs?.some(endsRun)
  ) {
    if (partialBreak(a, f, blocker))
      return plan(5, 'Afshar allows a single break at HQ. Use it on the last subroutine.')
  }
  if (a.kind === 'runner-ability' && id === 'bran_1_0') {
    const need = blocker.subs?.filter(endsRun).length ?? 0
    return need && r.clicks >= need
      ? plan(
          hard && price(x, blocker) > 5 ? 14 : 6,
          'Spend a click to break an end-the-run subroutine on this bioroid.',
        )
      : skip
  }
  if (!hard && cardHints[id]?.discount?.kind === 'weaken' &&
      x.breakers.some((b) => supports(b.id!, blocker) && strength(b) < strength(blocker)))
    return plan(21, 'Lower the ice’s strength first to save credits on the break.')
  return encounterValue(x, a, f, blocker) ?? skip
}

function optionsBudget(v: View) {
  const s = v.servers.find((s) => s.id === v.run?.server)
  return (
    v.runner.credits +
    (v.run?.credits || 0) +
    (s ? runFunding(v, s, '') - (v.corp.badPub || 0) : 0) +
    v.runner.other.reduce((n, t) => n + counters(t, 'credit'), 0)
  )
}

function encounterValue(x: Context, a: Action, b: Face, ice: Face): Plan | undefined {
  const { v } = x
  if (v.phase !== 'encounter-ice') return
  const unbroken = remaining(ice)
  if (!unbroken?.length) return
  const id = b.id || '',
    s = x.server(v.run?.server)
  const protection = 'Stop the dangerous subroutines using the available counters or credits.'
  const lower = 'Lower the ice’s strength to remove it or activate a breaker.'
  if (id === 'arruaceiras_crew' && a.abilityMode === 'trash') return plan(24, lower)
  if (id === 'arruaceiras_crew') {
    const reduction = breakPool(x).tools.reduce((n, t) =>
      n + (t.rule.kind === 'weaken' && !t.rule.onEncounter ? t.uses * t.rule.amount : 0), 0)
    if (strength(ice) <= 2 + reduction || x.runnerStyle().tags) return plan(19, lower)
  }
  if (cardHints[id]?.discount?.kind === 'weaken' && has(v.rig, 'arruaceiras_crew') && strength(ice) > 0)
    return plan(20, lower)
  if (id === 'banner') return plan(8, protection)
  if (a.abilityMode === 'install' && cardHints[id]?.batchPrograms) {
    const budget = optionsBudget(v)
    if (price(x, ice, s) > budget && hostedBreakerCost(x, b, ice, s) <= budget)
      return plan(10, 'Install the stored breaker now and use its installation-turn bonus.')
    return skip
  }
  if (id === 'self_modifying_code' || id === 'simulchip' || id === 'arissana_rocha_nahu_street_artist') {
    const budget = optionsBudget(v)
    if (price(x, ice, s) <= budget) return
    const cost = id === 'simulchip' ? simulchipCost(x, ice, s)
      : id === 'self_modifying_code' ? encounterInstallCost(x, id, ice, s, 0)
      : arissanaCost(x, ice, s)
    if (cost <= budget) return plan(6 + 4 / (1 + cost), 'Install a program you can afford to use during this encounter.')
  }
  if (a.breakCount !== undefined) {
    if (a.kind === 'runner-ability') {
      if (x.hard && !a.creditCost && !unbroken.some(t => subDanger(t.subEffect) >= 9)) return skip
      return plan(5, protection)
    }
    const costly = id === 'revolver' && a.abilityMode === 'trash'
    const free = a.creditCost === 0 || (cardHints[id]?.discount?.kind === 'break' && !cardHints[id]?.discount?.gripPump)
    const count = Math.min(a.breakCount, unbroken.length, 5)
    return plan((free ? 17 : costly ? 1 : 8) + count * 0.21 - 0.08 * (a.creditCost ?? 0), protection)
  }
  if (
    classes[id] &&
    supports(id, ice) &&
    strength(b) < strength(ice) &&
    a.dynamic === 'pump'
  ) {
    const all = breakCost(x, b, ice, s)
    const budget = optionsBudget(v)
    const partial = x.opponent?.list && all > budget && unbroken.some(t => t.subEffect?.core || t.subEffect?.trash)
    const limited = Number.isFinite(all) && !partial ? all : breakCost(x, b, { ...ice, subs: [unbroken[0]] }, s)
    if (limited <= budget)
      return plan(
        a.abilityMode === 'threat-pump' ? 16 : 6 - 0.08 * limited,
        'Reach the strength required to use this breaker.',
      )
  }
}
