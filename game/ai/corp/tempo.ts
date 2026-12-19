import { cardHints } from '../../registry.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, isAgenda, left, type Pick, type Plan, remote, spec, stealValue } from '../shared.ts'
import { iceFee } from '../encounters.ts'
import { centralDanger, centralExposure } from './centralAccess.ts'
import { recyclingPlan } from './recyclePlan.ts'
import { agendaRisk, alternateAccesses, centralAccesses } from './agendaRisk.ts'
import { winningContest } from './contest.ts'
import { scoringDefense } from './defense.ts'
import { withIce } from './hqCover.ts'
import { bonusAdvance, defaultServer, findScoringLine, incomeOnAdvance, lethalScore, scoringPoints } from './scoring.ts'

// One occupied, iced remote can turn an exposed five-advance install
// into an immediate Flood score next turn. Keep a different scoring
// room available, and recheck after any trash or loss of ice.
function prepareFlood(x: Context, target: Face, best: Pick, options: Pick[]) {
  const { v } = x, c = v.corp
  if (!c.hand.some(f => f.id === 'flood_the_market') || cardHints[target.id!]?.advancement) return
  const canFinish = (servers: Server[], credits: number, hand: Face[]) => {
    const next = { ...x, m: { ...x.m, usedTools: [], installedHQ: false },
      roots: servers.flatMap(s => s.root),
      v: { ...v, servers, corp: { ...c, playedDouble: false, hand, credits, clicks: 3, deck: c.deck - 1 } } }
    // A next-turn draw may restore one slot to HQ. Do not rely on its identity.
    return servers.some(s => remote(s) && s.ice.length && !s.root.length && findScoringLine(next, s, target, true))
  }
  function safe(servers: Server[], credits: number, hand: Face[]) {
    const state = { ...x, roots: servers.flatMap(s => s.root), v: { ...v, servers, corp: { ...c, hand, credits } } }
    return centralExposure(state, 'hq').hit < 0.5 && centralDanger(state) < 0.25
  }
  const bank = c.credits + c.clicks
  if (canFinish(v.servers, bank, c.hand) && safe(v.servers, bank, c.hand)) {
    const credit = options.find(p => p.action.kind === 'credit')
    if (credit) return { ...credit, score: best.score, reason: 'Keep the agenda in HQ for a score with a fresh set of clicks.' }
  }
  for (const p of options) {
    const a = p.action, s = x.server(a.server), f = x.face(a.card)
    if (a.kind !== 'play' || !s || !remote(s) || !f || !c.hand.includes(f)) continue
    const type = spec(f).type
    const filled = type === 'ice' && !s.ice.length && s.root.length ? { ...s, ice: [f] }
      : (type === 'asset' || type === 'upgrade') && s.ice.length && !s.root.length ? { ...s, root: [f] } : undefined
    if (!filled) continue
    const servers = v.servers.map(t => t === s ? filled : t)
    const hand = c.hand.filter(t => t !== f)
    const credits = (a.poolAfter ?? c.credits) + c.clicks - 1
    if (canFinish(servers, credits, hand) && safe(servers, credits, hand))
      return { ...p, score: best.score, reason: 'Complete a protected remote to score from HQ next turn.' }
  }
}

// A fresh set of clicks may let the Corp score directly from HQ.
// Prefer that route if the remote is contestable or the hand protected.
// Count only known cards, and leave the money for HQ's ice untouched.
export function bankScore(x: Context, best: Pick, options: Pick[]): Pick {
  const { v } = x, c = v.corp
  if (!x.opponent?.list || !c.deck || best.score >= 20 || best.install || x.roots.some(isAgenda)) return best
  const target = best.action.kind === 'play' ? x.face(best.action.card) : undefined
  const expose = target && isAgenda(target)
  if (!expose && (best.score >= 9 || best.action.kind === 'credit' || best.action.kind === 'ability')) return best
  if (expose) {
    const setup = prepareFlood(x, target, best, options)
    if (setup) return setup
  }
  const money = c.credits + c.clicks
  const next = { ...x, v: { ...v, corp: { ...c, clicks: 3, credits: money, deck: c.deck - 1 } } }
  for (const card of c.hand) {
    if (!isAgenda(card) || cardHints[card.id!]?.advancement) continue
    const wins = c.points + scoringPoints(x, card) >= c.goal
    if (expose && card !== target && !wins) continue
    const line = findScoringLine(next, defaultServer, card, true)
    if (!line || (line.uid && !c.hand.some(t => t.uid === line.uid))) continue
    const cost = line.cost + Math.max(0, left(card) - line.amount)
    if (cost > money || (!expose && cost <= c.credits)) continue
    const hq = x.server('hq')!
    // A score from HQ needs no scoring server overnight. If the
    // Runner can answer the proposed remote, put the spare layer
    // where the agenda will actually wait. A forced rez can delay
    // the score, so reassess the line after the Runner's turn.
    const newIce = best.action.server === 'new' && target && spec(target).type === 'ice'
    if (newIce && !hq.ice.length && money > cost) {
      const cover = options.find(p => p.action.card === target.uid && p.action.server === 'hq')
      const site = { ...defaultServer, ice: [target] }
      if (cover && winningContest(x, site, card, scoringDefense(x, site, c.credits), c.credits) &&
          centralExposure(withIce(x, hq, target).next, 'hq').hit < centralExposure(x, 'hq').hit)
        return { ...cover, score: best.score, reason: 'Protect the agenda in HQ while saving for a score from hand.' }
    }
    const entry = scoringDefense(x, hq, money - cost)
    const canDefend = newIce && money === cost && scoringDefense(x, hq, money).stop
    if (!canDefend && !entry.stop && entry.toll <= v.runner.credits + 3) {
      if (!expose || c.hand.length < 3 || x.strategy.multiHQ) continue
      const site = x.server(best.action.server) ?? defaultServer
      if (!winningContest(x, site, target, scoringDefense(x, site, c.credits), c.credits)) continue
    }
    // Cash out exposed income before thinning HQ with a transaction.
    const income = options.find(t => t.action.kind === 'ability' && t.action.id === 'regolith_mining_license' &&
      counters(x.face(t.action.card), 'credit') >= 3) ??
      options.find(t => t.action.kind === 'play' && t.action.id === 'hedge_fund') ??
      options.find(t => t.action.kind === 'credit')
    if (income) return { ...income, score: best.score, reason: 'Bank the credits and keep the agenda in HQ for a score next turn.' }
  }
  return best
}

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
  const remaining = c.hand.filter(t => t !== card && t !== agenda && t !== install?.cover &&
    t.uid !== tool && !line?.more?.includes(t.uid))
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
    let alternate = rd && via ? agendaRisk(shuffled, rd, via, undefined, undefined, top) : undefined
    const hq = x.server('hq'), sneak = alternateAccesses(v, site, c.points, 'hq')
    if (hq && sneak) {
      const risk = agendaRisk(after, hq, sneak)
      if (risk && risk.win > (alternate?.win ?? 0)) alternate = risk
    }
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
