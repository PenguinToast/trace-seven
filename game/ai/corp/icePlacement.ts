import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { has, isAgenda, left, plan, type Plan, remote, skip, spec, stealValue } from '../shared.ts'
import { iceFee } from '../encounters.ts'
import { addedDefense, gripAnswerRisk, iceThreat, protection, scoringDefense, serverDefense, trap } from './defense.ts'
import { agendaRisk, alternateAccesses } from './agendaRisk.ts'
import { centralDanger, centralExposure } from './centralAccess.ts'
import { deepDive } from './splitRuns.ts'
import { withIce } from './hqCover.ts'
import { cashOutAfterInstall } from './strategy.ts'
import { afterArchives } from './contest.ts'
import { protectMission } from './mission.ts'
import { agendaRoom, bonusAdvance, fortress, incomeOnAdvance } from './scoring.ts'

type Placement = {
  budget: number
  cost: number
  coverage: number
  defense: number
  agendas: Face[]
  deployed: boolean
  attrition: boolean
  hit?: number
}

function remotePriority(x: Context, s: Server, site: Placement, occupied: boolean): number | undefined {
  const { v, easy, hard } = x
  const { corp: c, runner: r } = v
  const { cost, coverage, defense, agendas, deployed, attrition } = site
  let score: number
  // An income or damage asset blocks an ordinary agenda install. It
  // cannot be the only scoring remote, even if it already has ice.
  if (!s.ice.length && v.servers.some(other => {
    if (!remote(other) || !other.ice.length) return false
    if (x.strategy.shared && other.root.some(f => spec(f)?.type === 'asset' && !trap(f))) return false
    return !(x.strategy.nbnScoring && other.id === 'remote1' && other.root.some(f => spec(f)?.type === 'asset'))
  })) return
  if (occupied && !s.root.some(isAgenda) && !has(s.root, 'urtica_cipher')) return
  const blocked = v.servers.some(other => remote(other) && other.ice.length &&
    other.root.some(f => spec(f)?.type === 'asset' && !trap(f)))
  if (x.strategy.shared && blocked && c.clicks > 1 &&
      agendas.length && !deployed && !s.ice.length && !occupied &&
      coverage >= 2 && cost <= site.budget) return 10.3
  const enoughDefense = hard ? Math.min(r.credits + 5, 13) : easy ? 2 : 6
  if (!agendas.length && !deployed) score = hard ? 4.5 : 3.3
  else if (!s.ice.length) {
    if (easy) score = 5.5
    else if (attrition) score = 6
    else score = fortress(x) ? 8 : hard ? 7.5 : 6.3
  } else if (defense < enoughDefense) score = fortress(x) ? 6.55 : hard ? 7.3 : 6.9
  else score = 3.7
  if (coverage < 1.3) return
  if (hard && c.credits < s.ice.length + cost && deployed) score -= 3
  return score
}

function centralPriority(x: Context, s: Server, site: Placement, redTeam: boolean) {
  const { v, hard } = x
  const { corp: c, runner: r } = v
  const { cost, coverage, defense, agendas, deployed, attrition, budget } = site
  let score: number
  const multiHQ = s.id === 'hq' && x.strategy.multiHQ
  const rd = s.id === 'rd'
  const pressure = rd ? x.strategy.multiRD : agendas.length > 1 || (agendas.length > 0 && multiHQ)
  if (!rd && !agendas.length) score = 2.7
  else if (attrition) score = 8
  else if (fortress(x)) score = rd ? 4.55 : 4.45
  else score = rd ? 6.3 : 6.25
  if (pressure && hard) score += 1.1
  if (s.ice.length) {
    if (hard) score -= pressure && defense <= 10 ? 0.5 : fortress(x) ? 1.3 : 2.5
    else score -= pressure && defense <= 4 ? 1.5 : 3.2
  }
  // Once a breaker makes entry cheap, the first layer no longer
  // protects a concentrated HQ or stops repeat visits to R&D.
  if (hard && defense <= 2.5 && s.ice.length < 2 && coverage >= 3 && cost <= budget - s.ice.length) {
    if (s.id === 'hq') {
      // With strong ice and clicks to spare, move a lone short
      // agenda to a scoring remote instead of guarding it in hand.
      const canRush =
        !deployed &&
        agendas.length === 1 &&
        left(agendas[0]) <= 3 &&
        c.clicks >= 2 &&
        coverage >= 7 &&
        c.credits >= cost
      const risk = site.hit ?? agendas.length / Math.max(1, c.hand.length - 1)
      const payoff = multiHQ || x.strategy.hqIncome
      if (!canRush && (risk >= 0.25 || (payoff && agendas.length)))
        score = Math.max(score, 8.1 + Math.min(1, risk))
      else if (payoff && !s.ice.length) score = Math.max(score, 5.4)
    } else if (pressure || s.ice.length) score = Math.max(score, pressure ? 8.3 : 6.1)
    // Weight a possible repeat event by the expected extra agendas seen.
    // Without live multiaccess the single-card hit rate is agenda density.
    // Finish a deployed agenda before diverting ice to a speculative threat.
    const repeat = rd ? x.strategy.repeatRD : x.strategy.repeatHQ
    if (repeat && !pressure && site.hit && !deployed)
      score += Math.max(0, 8.3 - score) * Math.min(1, repeat * site.hit)
  }
  // Repeated cheap central visits can fund the next attack. Add
  // a payable tax even when no single layer will stop the Runner.
  const runIncome = redTeam || has(v.rig, 'pennyshaver') || r.identity.id === 'zahya_sadeghi_versatile_smuggler'
  if (
    hard && runIncome && (s.id === 'rd' || agendas.length || redTeam) &&
    defense < 4.5 && coverage >= 1.3 && s.ice.length < 3 && cost <= budget - s.ice.length
  )
    score = Math.max(score, multiHQ && agendas.length ? 9 : 8)
  return score
}

function closeCentral(x: Context, s: Server, f: Face) {
  const before = centralDanger(x)
  if (before < 0.25) return
  const relief = before - centralDanger(withIce(x, s, f).next)
  if (relief >= 0.15)
    return plan(x.v.corp.clicks === 1 ? 12 + relief * 4 : 9 + relief,
      'Cut the risk of a winning steal across the Runner’s next turn.')
}

export function installIce(x: Context, s: Server, f: Face, occupied: boolean): Plan {
  const { v, hard } = x
  const c = v.corp
  const budget = c.credits + c.clicks - 1
  const agendas = c.hand.filter(isAgenda)
  const scoringRoom = v.servers.find(room => room.root.some(isAgenda))
  const deployed = !!scoringRoom
  const attrition = hard && !!x.m.corpStyle?.attrition
  const id = f.id!
  if (c.credits < s.ice.length) return skip
  let missionThreat: number | undefined
  if (v.mission) {
    missionThreat = iceThreat(x, f, s)
    const protect = protectMission(x, s, f, missionThreat)
    if (protect) return protect
    if (v.mission.id === 'ballots' && remote(s) && !v.mission.targets.includes(s.id)) return skip
  }
  const cost = x.opponent?.list ? iceFee(x, f, s) : spec(f).cost ?? 0
  if (x.opponent?.list && v.phase === 'action' && !deployed &&
      !remote(s) && cost + s.ice.length <= budget) {
    const urgent = c.clicks === 1 ? closeCentral(x, s, f) : undefined
    // Deep Dive needs all three successes. Even an empty Archives can
    // be the cheapest place to stop it or take away the second pick.
    const dive = deepDive(x)
    if (dive && cost + s.ice.length <= c.credits) {
      const { next } = withIce(x, s, f)
      const after = deepDive(next)
      const denied = dive.chance * (dive.hit + dive.split - (after ? after.hit + after.split : 0))
      if (denied >= 0.25 && centralDanger(next) <= centralDanger(x)) {
        const score = Math.max(urgent?.score ?? 0, 9.5 + denied * 2)
        const price = cost + s.ice.length
        const ordinary = s.id === 'archives' ? 0 : x.strategy.breach(s, f)?.hit ?? 0
        return plan(score - 0.05 * price + 0.04 * ordinary, 'Block a required central run to deny Deep Dive.')
      }
    }
    if (urgent) return urgent
  }
  // Don't pay to stack more ice on a vacant scoring server if we
  // couldn't even rez the new outer layer after installing it.
  if (hard && x.strategy.shared && v.phase === 'action' && remote(s) &&
      s.ice.length >= 2 && !occupied && s.ice.length + cost > budget) return skip
  const redTeam = has(v.rig, 'red_team')
  if (x.opponent?.list && v.phase === 'action' && cost + s.ice.length <= budget) for (const pile of ['rd', 'hq']) {
    const via = alternateAccesses(v, s, v.corp.points, pile)
    const target = x.server(pile)
    if (!via || !target) continue
    const risk = agendaRisk(v, target, via, undefined, undefined, x.rd)
    if (risk?.hit && (risk.win || via > 1)) {
      const before = scoringDefense(x, s, budget)
      const after = scoringDefense(x, { ...s, ice: s.ice.concat(f) }, budget - s.ice.length)
      if (!before.stop && before.tax <= v.runner.credits + 2 && (after.stop || after.tax >= before.tax + 2))
        return plan(10 + 2 * risk.win + Math.min(8, after.tax) * 0.15,
          pile === 'rd' ? 'Protect the route the Runner can use to breach R&D.' : 'Protect agendas in HQ from repeated random accesses.')
    }
  }
  if (x.opponent?.list && scoringRoom && (s.id === 'hq' || s.id === 'rd') && v.phase === 'action') {
    // Reserve the scoring remote's rez costs. Compare whole turns before
    // and after paying for the new layer and taking its card out of HQ.
    const cash = budget - serverDefense(x, scoringRoom, Infinity).paid
    if (cost + s.ice.length > cash) return skip
    const state = cash === c.credits ? x : { ...x, v: { ...v, corp: { ...c, credits: cash } } }
    const before = centralExposure(state, s.id)
    if (!before.hit) return skip
    const after = centralExposure(withIce(state, s, f).next, s.id)
    const relief = before.hit - after.hit + 2 * (before.win - after.win)
    if (relief < 0.1) return skip
    // Keep a required advance ahead of any optional layer.
    return plan(Math.min(10.5, 5 + 9 * relief), 'Lower the risk of a central steal while keeping the scoring remote funded.')
  }
  if (s.id === 'archives') {
    if (x.opponent?.list && v.phase === 'action' && has(v.rig, 'baker') && cost + s.ice.length <= budget) {
      const { next } = withIce(x, s, f)
      const exposure = (state: Context) => Math.max(...(['hq', 'rd'] as const).map(pile => {
        const risk = centralExposure(state, pile)
        return risk.hit + risk.win
      }))
      const relief = exposure(x) - exposure(next)
      if (relief >= 0.15)
        return plan(10 + 2 * relief, 'Guard Archives to cut off a route past the ice on HQ and R&D.')
    }
    if (!hard || s.ice.length || cost > budget) return skip
    const risk = x.strategy.breach(s)
    const urgent = risk ? risk.hit > 0 : c.discard.some(isAgenda)
    // Asset-heavy decks rarely have ice to spare for denying income.
    if (!urgent && !(redTeam && (x.m.corpStyle?.ice ?? 0) >= 0.3)) return skip
    const tax = missionThreat ?? iceThreat(x, f, s)
    if (tax < 1.3) return skip
    return plan(
      (urgent ? 10 + 2 * (risk?.win ?? 0) : 5.6) + tax * 0.2 - cost * 0.22,
      urgent ? 'Guard the agendas in Archives.' : 'Cut off an easy source of credits for Red Team.',
    )
  }
  if (
    deployed &&
    s.ice.length &&
    v.servers.some(
      (room) => room.root.some(isAgenda) && protection(x, room, c.credits - s.ice.length) === 0,
    )
  )
    return skip
  // A new outer layer can strand the inner one. Compare the routes
  // after paying the installation fee, spending limited break tools in
  // encounter order. Horizontal decks also get value from covering a
  // remote for their operations, even before they can rez its ice.
  const scoring = x.opponent?.list && v.phase === 'action' && remote(s) &&
    (s.root.some(isAgenda) || (!occupied && agendas.length > 0))
  const before = scoring ? scoringDefense(x, s, budget) : undefined
  const defense = before?.tax ?? protection(x, s, budget)
  const after = scoring ? scoringDefense(x, { ...s, ice: [...s.ice, f] }, budget - s.ice.length) : undefined
  // A single bypass can make every first layer look worthless. Try a
  // pair we can install this turn before stacking more ice on a central.
  if (after && after.tax < 1.3 && !deployed && s.id === 'new' && c.clicks >= 2 &&
      x.server('hq')?.ice.length && x.server('rd')?.ice.length &&
      !v.servers.some(room => remote(room) && room.ice.length) && !c.discard.some(isAgenda)) {
    const first = withIce(x, s, f)
    for (const outer of first.next.v.corp.hand) {
      if (spec(outer).type !== 'ice' ||
          !v.actions.some(a => a.card === outer.uid && a.server === 'new')) continue
      const { covered, next } = withIce(first.next, first.covered, outer)
      const guard = scoringDefense(next, covered, next.v.corp.credits)
      const cash = next.v.corp.credits - guard.paid
      if ((!guard.stop && guard.tax < 3) || !agendas.some(t => left(t) <= cash) ||
          scoringDefense(x, { ...s, ice: [outer] }, budget).tax >= 1.3 ||
          centralDanger({ ...next, v: { ...next.v, corp: { ...next.v.corp, credits: cash } } })) continue
      return plan(7, 'Build a scoring remote with two layers that the Runner cannot both pass for free.')
    }
  }
  // Protect and install in one turn before the Runner finds a breaker.
  // Removing the last winning steal from HQ can also justify reinforcing
  // a room with an existing stop that the opposing list could answer.
  if (after?.stop && !occupied && !deployed && agendas.length && c.clicks >= 2) {
    const funds = c.credits - s.ice.length - after.paid
    const { covered, next } = withIce(x, s, f)
    for (const card of agendas) {
      const rescue = agendas.length === 1 && c.deck > 2 &&
        v.runner.points + stealValue(card.id!) >= v.runner.goal &&
        left(card) <= 3 + bonusAdvance(x) && funds + incomeOnAdvance(x) >= 3
      if (!rescue && (funds < 3 || funds + incomeOnAdvance(x) < left(card) ||
          left(card) > c.clicks + 1 + bonusAdvance(x) || before?.stop)) continue
      if (agendaRoom(next, covered, card).score < 10 || v.servers.some(room =>
        remote(room) && room.ice.length && !room.root.some(t => spec(t).type === 'asset') &&
        agendaRoom(x, room, card).score >= (rescue ? 1 : 10))) continue
      if (rescue)
        return plan(13 + Math.min(20, after.tax) * 0.1 - after.paid * 0.02,
          'Defend a remote to move the winning agenda out of HQ this turn.')
      return plan(11.5 + Math.min(after.tax, 10) / 10 - gripAnswerRisk(x, f, s),
        'Defend a remote and threaten a funded score before the Runner finds a breaker.')
    }
  }
  let gain = 0
  if (x.opponent?.list && v.phase === 'action' && !(x.strategy.expandRemotes && remote(s))) {
    const remaining = budget - s.ice.length
    if (cost > remaining) return skip
    if (s.ice.length) {
      gain = (after?.tax ?? protection(x, { ...s, ice: [...s.ice, f] }, remaining)) - defense
      if (gain <= 0) return skip
    }
  }
  const duplicate = s.ice.some((i) => i.id === id)
  const coverage = after && !s.ice.length ? after.tax : missionThreat ?? addedDefense(x, s, f, budget)
  // Compare the chance of a steal after this ice leaves HQ. Give
  // extra weight to a breach that can end the game on the spot.
  const immediate = remote(s) ? undefined : x.strategy.breach(s, f)
  const second = immediate?.hit && !immediate.win ? afterArchives(x, s, f) : undefined
  const risk = second?.win ? second : immediate
  const urgency = risk ? risk.hit + 1.5 * risk.win : 0
  // A cheap route through existing ice can still give up the game or
  // invite multiaccess. A listed event may justify another layer, but
  // only count actual access bonuses in the chance of a winning steal.
  if (risk?.hit && defense <= 2.5 && gain >= 1.3 && coverage >= 2) {
    const pressure = s.id === 'rd' ? x.strategy.multiRD || x.strategy.repeatRD >= 0.5
      : x.strategy.multiHQ || x.strategy.repeatHQ >= 0.5
    if (risk.win || pressure)
      return plan(10 + urgency + Math.min(gain, 8) * 0.15, 'Reinforce a central the Runner can breach cheaply.')
  }
  if (x.strategy.shared && s.id === 'rd' && !s.ice.length && coverage >= 1.3 && cost <= budget &&
      (x.strategy.multiRD || (risk && risk.win >= 0.5)))
    return plan((risk ? 10 + urgency : 10.9) + Math.min(coverage, 8) * 0.15, 'Protect R&D before the next multiaccess run.')
  // With clicks left, a single short agenda can still move to a
  // scoring remote instead of spending the only ice guarding HQ.
  const urgentHQ = risk && (risk.win > 0 || (risk.hit >= 0.5 && (x.strategy.multiHQ || agendas.length > 1 || c.clicks === 1)))
  if (s.id === 'hq' && urgentHQ && (x.strategy.multiHQ || !s.ice.length) && defense < 3 &&
      coverage >= 2 && cost <= budget - s.ice.length)
    return plan(10 + urgency + Math.min(coverage, 8) * 0.15, 'Keep a thin HQ from giving up an agenda on one cheap run.')
  // Even an empty HQ can become a free steal on the next draw. Once
  // the other central has two layers, buy a first payable toll here.
  if (x.strategy.shared && hard && !s.ice.length && (s.id === 'hq' || s.id === 'rd') &&
      (x.server(s.id === 'hq' ? 'rd' : 'hq')?.ice.length ?? 0) >= 2 &&
      cost <= budget && coverage >= 1.3)
    return plan(9.6 + Math.min(coverage, 8) * 0.08, 'Close the open central before stacking more ice on the other one.')
  // A thin ice suite can also be the scoring engine. While the deck
  // needs occupied remotes, keep the central threat checks above, but
  // let the next spare ice compete for a remote on its actual merits.
  if (x.m.corpStyle?.swarm && x.m.corpStyle.ice < 0.23 && !(x.opponent?.list && x.strategy.expandRemotes)) {
    // A long agenda needs all three clicks next turn. Once both
    // centrals have ice, use the spare stop to open a scoring server.
    if (after?.stop && !occupied && !deployed &&
        x.server('hq')?.ice.length && x.server('rd')?.ice.length &&
        !v.servers.some(room => remote(room) && room.ice.length && scoringDefense(x, room, c.credits).stop) &&
        agendas.some(card => c.credits >= s.ice.length + after.paid + left(card)))
      return plan(9.2, 'Set up a scoring remote while both centrals have ice.')
    // Sparse ice protects cards in HQ and the top of R&D. An otherwise
    // undefended acceleration upgrade deserves the first spare layer.
    if (remote(s) && has(s.root, 'the_holo_man') && !s.ice.length)
      return plan(10, 'Protect the engine that lets you score in one turn.')
    if (!remote(s) && s.ice.length < 2) {
      return plan(
        (s.ice.length ? 7.5 : 10.6) + (s.id === 'hq' ? (agendas.length ? 0.5 : -2) : 0) + coverage * 0.08,
        'Use scarce ice where it restricts repeated central access.',
      )
    }
  }
  if (x.strategy.expandRemotes && remote(s)) {
    // Flood the Market counts occupied, protected remotes. Reuse the
    // existing vacant lane before spending another click on an empty one.
    const vacant = v.servers.filter(room => remote(room) && !room.root.length && room.ice.length).length
    const { reserveRoom } = x.strategy
    if (!s.root.length && !s.ice.length) {
      if ((reserveRoom && vacant) || (x.opponent?.list && vacant >= 2)) return skip
      if (reserveRoom && !deployed && agendas.length && coverage >= 1.3 && cost <= budget)
        return plan(10.3, 'Build a scoring remote while the assets keep paying.')
    }
    if (s.ice.length)
      return plan(0.1, 'Use one ice per remote to maximize the strength of your operations.')
    const occupiedPriority = s.root.length && cashOutAfterInstall(x) ? 9.7 : 8.8
    return plan(
      (s.root.length ? occupiedPriority : 6.6) + coverage * 0.08,
      'Build multiple defended remotes to multiply credit or advancement effects.',
    )
  }
  const site = { cost, budget, coverage, defense, agendas, deployed, attrition, hit: risk?.hit }
  let score = remote(s)
    ? remotePriority(x, s, site, occupied)
    : centralPriority(x, s, site, redTeam)
  if (score === undefined) return skip
  score +=
    (attrition ? 0.85 : fortress(x) ? 0.16 : hard ? 0.2 : 0.31) * (coverage - 3.2) -
    Math.max(0, cost - budget) * 0.42
  if (after?.stop && !s.ice.length && c.hand.some(t => t !== f && spec(t).type === 'ice'))
    score -= gripAnswerRisk(x, f, s)
  score -= s.ice.length * 0.95 + (duplicate ? 1.3 : 0) + cost * 0.065
  // Even a costly HQ can give up the game. Consider another layer
  // before spending the ice elsewhere, below a funded scoring window.
  if (s.id === 'hq' && x.opponent?.list && v.phase === 'action' && !deployed &&
      c.clicks > 1 && agendas.length && score < 10) {
    const urgent = closeCentral(x, s, f)
    if (urgent && urgent.score > score) return urgent
  }
  // Use a spare click to protect a payable R&D breach. Price the
  // whole route after installation and keep enough to defend HQ too.
  if (s.id === 'rd' && !deployed && risk?.hit && (risk.win || x.strategy.multiRD) &&
      score < 5 && gain >= 2 && defense > 2.5 && defense <= v.runner.credits + 3 && x.opponent?.list) {
    const hq = x.server('hq')
    if (hq && !x.strategy.breach(hq, f)?.win) {
      const funds = c.credits - s.ice.length - serverDefense(x, hq, c.credits).paid
      const next = scoringDefense(x, { ...s, ice: s.ice.concat(f) }, funds)
      if (next.tax >= defense + 2) {
        const closes = next.stop || next.tax > v.runner.credits + 3
        score = Math.max(score, (closes ? 4.5 : 3.4) + Math.min(8, gain) * 0.05)
      }
    }
  }
  return plan(
    score,
    remote(s)
      ? 'Protect a remote before installing an agenda. Keep credits available to rez this ice.'
      : s.id === 'rd'
        ? 'Force the Runner to deal with ice before seeing your next draw.'
        : 'Protect agendas in HQ from repeated random accesses.',
  )
}
