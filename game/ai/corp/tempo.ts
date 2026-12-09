import { cardHints } from '../../registry.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { isAgenda, left, type Plan, remote, spec, stealValue } from '../shared.ts'
import { iceFee } from '../encounters.ts'
import { recyclingPlan } from './recyclePlan.ts'
import { agendaRisk, alternateAccesses, centralAccesses } from './agendaRisk.ts'
import { scoringDefense } from './defense.ts'
import { bonusAdvance, defaultServer, findScoringLine, incomeOnAdvance, lethalScore, scoringPoints } from './scoring.ts'

type Pick = Plan & { action: Action }

// Compare actual alternatives before committing to an install. Do not
// interrupt choices, an agenda already on the table or a winning score.
export function protectCentral(x: Context, best: Pick, evaluate: (a: Action, f: Face) => Plan): Pick {
  const { v } = x
  const { corp: c, runner: r } = v
  const { action, install } = best
  if (!x.opponent?.list || v.phase !== 'action' || action.kind !== 'play' ||
      c.deck < 2 || x.roots.some(isAgenda)) return best
  const card = x.face(action.card)
  if (!card) return best
  const direct = cardHints[card.id!]?.scoreAsAgenda
  const reclaim = install?.reclaim
  if (!direct && !install && !isAgenda(card)) return best
  const agenda = install?.agenda ?? card
  const route = cardHints[card.id!]?.advancedInstall
  const reward = route?.from === 'archives' ? cardHints[agenda.id!]?.outsideHQBonus : undefined
  const line = install || direct ? undefined : findScoringLine(x, x.server(action.server) ?? defaultServer, agenda, true)
  const needed = Math.max(0, left(agenda) - (route?.counters ?? 0) - (reward?.counters ?? 0))
  const immediate = !!direct || !!reclaim || !!line || (route?.from === 'archives' && !needed)

  // Price advances due before passing the turn. The operation, any covering
  // ice and the accelerator also leave HQ, changing its agenda density.
  const steps = immediate ? Math.max(0, needed - (line?.amount ?? 0)) : Math.max(0, needed - 3 - bonusAdvance(x))
  const budget = reclaim ? c.credits - reclaim.cost : (action.poolAfter ?? c.credits - (action.creditCost ?? 0)) + (reward?.credits ?? 0) -
    (line?.cost ?? 0) - steps + (steps && !line?.amount && !route?.counters ? incomeOnAdvance(x) : 0)
  if (immediate && !direct && !reclaim && lethalScore(x, agenda, budget)) return best
  const tool = reclaim?.tool ?? line?.uid
  const capacity = cardHints[x.face(tool)?.id ?? '']?.recycleAdvance
  const remaining = c.hand.filter(t => t !== card && t !== agenda && t !== install?.cover && t.uid !== tool)
  const payment = capacity && recyclingPlan({
    ...x, v: { ...v, corp: { ...c, hand: remaining, credits: budget } },
  }, agenda, capacity)
  const recycled = payment ? payment.fromHand.concat(payment.fromArchives) : []
  const hand = remaining.filter(t => !recycled.includes(t))
  const discard = c.discard.filter(t => t !== agenda && !recycled.includes(t))
  // Reclaiming a stolen agenda raises the points needed to win on a breach.
  const runner = reclaim ? { ...r, points: r.points - stealValue(agenda.id!, true) } : r
  const after = { ...v, runner, corp: { ...c, hand, discard, credits: budget } }
  const projected = { ...x, v: after }
  const points = c.points + (direct ?? scoringPoints(projected, agenda))
  const wins = points >= c.goal
  if (immediate && wins) return best

  // The deck estimator subtracts all known zones. Leave spent tools and
  // scored cards accounted for, moving only the actual payment into R&D.
  const shuffled = recycled.length ? {
    ...v, runner, corp: { ...c, deck: c.deck + recycled.length,
      hand: c.hand.filter(t => !recycled.includes(t)), discard: c.discard.filter(t => !recycled.includes(t)) },
  } : { ...v, runner }
  const rd = x.server('rd')
  let guard: Pick | undefined
  for (const site of v.servers) {
    if (remote(site)) continue
    const before = x.strategy.breach(site)
    const via = alternateAccesses(v, site, immediate ? points : c.points)
    const top = recycled.length ? undefined : x.rd
    const alternate = rd && via ? agendaRisk(shuffled, rd, via, undefined, undefined, top) : undefined
    const ordinary = site.id === 'rd' && !reclaim && !recycled.length
      ? before : agendaRisk(site.id === 'rd' ? shuffled : after, site, centralAccesses(v, site), undefined, undefined, top)
    const risk = alternate && alternate.win > (ordinary?.win ?? 0) ? alternate : ordinary
    if (!before || !risk?.win) continue
    const concentrated = !wins && risk.hit >= 0.5 && risk.hit > before.hit
    const lethal = risk.win >= 0.75
    const repeat = site.id === 'rd' ? x.strategy.repeatRD : site.id === 'hq' ? x.strategy.repeatHQ : 0
    const pressure = risk.win >= 0.25 && ((site.id === 'rd' && risk.win > before.win) || repeat >= 0.5 || risk === alternate ||
      (site.id === 'rd' ? x.strategy.multiRD : site.id === 'hq' && x.strategy.multiHQ))
    if (!lethal && !concentrated && !pressure && budget >= c.credits) continue
    const exposed = scoringDefense(projected, site, budget)
    if (exposed.stop || exposed.tax > r.credits + 3) continue

    // Buy the missing credit if it funds both plans. Against a likely
    // winning breach, keep the stop even if scoring has to wait a turn.
    const reserve = lethal ? c.credits + 1 : budget + 1
    if (budget < c.credits && scoringDefense(projected, site, reserve).stop) {
      const credit = v.actions.find(t => t.kind === 'credit')
      if (credit) return { action: credit, score: best.score, reason: 'Keep the central defense funded while scoring.' }
    }
    if (!lethal && !concentrated && !pressure) continue
    for (const a of v.actions) {
      if (a.kind !== 'play' || a.server !== site.id || a.secondary) continue
      const ice = x.face(a.card)
      const funds = a.poolAfter ?? c.credits - site.ice.length
      if (!ice || spec(ice).type !== 'ice' || iceFee(x, ice, site) > funds) continue
      const defense = evaluate(a, ice)
      if (defense.score <= (guard?.score ?? 0)) continue
      const protection = scoringDefense(x, { ...site, ice: [...site.ice, ice] }, funds)
      if (protection.stop || (pressure && protection.tax > r.credits + 3))
        guard = { action: a, ...defense }
    }
  }
  return guard ?? best
}
