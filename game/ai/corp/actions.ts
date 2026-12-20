import type { Action, Face } from '../../types.ts'
import { cardHints, icePreview } from '../../registry.ts'
import type { Context } from '../context.ts'
import { iceEffects, iceFee, planBreak, removeIce } from '../encounters.ts'
import { rezPrice, scoringDefense, serverDefense } from './defense.ts'
import { introductoryInstall } from './intro.ts'
import { advancedInstallPlay, coverDeferredScore } from './advancedInstall.ts'
import { historicalAdvance, historicalAbility, historicalResource, historicalRez } from './historical.ts'
import { corpInstall, hostedInstall } from './install.ts'
import { assetCover, plausibleDecoy } from './decoy.ts'
import { leoStop } from './leo.ts'
import { distinctPlay, mirrormorph } from './mirrormorph.ts'
import { missionAction } from './mission.ts'
import { nextScore } from './scoreAgain.ts'
import { basicPurge, reopensRemote } from './purge.ts'
import { spendsLastTurns, unsafeArcology, unsafeOperation } from './drawCount.ts'
import { exposesTop, moveTopAgenda, winningDraw } from './research.ts'
import { centralExposure } from './centralAccess.ts'
import { afterArchives } from './contest.ts'
import { remainingDeck } from '../remaining.ts'
import { corpTraits } from '../traits.ts'
import { assetAbility, rezAsset } from './rezAssets.ts'
import { holdWall } from './rezIce.ts'
import { upgradeAbility, rezUpgrade, stoppedByUpgrade } from './rezUpgrades.ts'
import { rezTurnAsset, turnAssetAbility } from './turnAssets.ts'
import {
  bonusAdvance,
  canScoreByAdvancing,
  defaultServer,
  findScoringLine,
  fortress,
  incomeOnAdvance,
  prioritizeScore,
  purgeableScoreLock,
  protectedRemotes,
  scoreReserve,
  scoringPosition,
  type ScoringPosition,
} from './scoring.ts'
import { acceleration, damage, economy, fundTags, lethalResponse, playOperation, setupDamage, agendasInArchives, tags } from './tactics.ts'
import { counters, has, isAgenda, left, plan, type Plan, remote, skip, spec, stealValue } from '../shared.ts'

export const hardReserve = 14

// The ordinary bank target is a ceiling. Once the Corp can rez its
// defenses and still fund a score or a transaction, prefer development
// to single credits. A live score and tactical payments take precedence.
function creditTarget(x: Context) {
  const ceiling = x.hard ? hardReserve : 9
  if (!x.skirmish || x.easy) return ceiling
  const c = x.v.corp
  let spending = has(c.hand, 'government_subsidy') ? 10 : 5
  for (const f of c.hand) if (isAgenda(f)) spending = Math.max(spending, left(f))
  let defense = 0
  for (const s of x.v.servers) {
    for (const f of s.ice) if (!f.rezzed) defense += iceFee(x, f, s)
    for (const f of s.root) {
      if (isAgenda(f)) spending = Math.max(spending, left(f))
      if (!f.rezzed && spec(f).type === 'upgrade') defense += spec(f).cost ?? 0
    }
    if (defense + spending >= ceiling) return ceiling
  }
  return Math.min(ceiling, defense + spending)
}

// Score one menu at a time. Mission objectives can override ordinary
// strategy; otherwise secure the scoring line before considering other plays.
export function corpPolicy(x: Context) {
  let position: ScoringPosition | undefined
  const hit = x.v.phase === 'action' && lethalResponse(x)
  return (a: Action, f?: Face): Plan => {
    if (a === hit) return plan(79, 'Play enough damage operations to exhaust both the Runner’s credits and grip.')
    const mission = missionAction(x, a, f)
    if (mission) return mission
    position ??= scoringPosition(x)
    const ordinary = prioritizeScore(x, position, a, f) ?? corpAction(x, position, a, f)
    if (!x.hard || x.v.corp.identity.id !== mirrormorph || x.v.phase !== 'action') return ordinary
    const c = x.v.corp
    if (a.kind === 'credit' && !position.installed && c.clicks === 3 && !x.m.mirrorActions?.length) {
      const funded = {
        ...x, m: { ...x.m, mirrorActions: ['credit'] },
        v: { ...x.v, corp: { ...c, clicks: 2, credits: c.credits + 1 } },
      }
      if (c.hand.some(t => isAgenda(t) && findScoringLine(funded, defaultServer, t, true)))
        return plan(24, 'Gain a credit first to fund a score from HQ with Mirrormorph.')
    }
    return distinctPlay(x, a, ordinary)
  }
}

function corpAction(x: Context, position: ScoringPosition, a: Action, f?: Face): Plan {
  const { v, hard } = x
  const money = v.corp.credits
  const { installed, fullBudget } = position
  switch (a.kind) {
    case 'credit': {
      if (setupDamage(x, 'credit')) return plan(78, 'Take credits to finish a damage sequence before the Runner can draw.')
      // If one basic credit unlocks a transaction, fund it while a click
      // remains to play it. Do not take that click from a live score.
      if (hard && x.strategy.shared && !installed && v.corp.clicks >= 2 &&
          ((money === 4 && has(v.corp.hand, 'hedge_fund')) ||
           (money === 9 && has(v.corp.hand, 'government_subsidy'))))
        return plan(8.2, 'Take one credit to play the income operation before the turn ends.')
      if (fundTags(x)) return plan(8.1, 'Fund the extra tags before the last click.')
      const reserve = scoreReserve(x, position)
      if (reserve?.funded && !reserve.spareClick)
        return plan(8.1, 'Save enough to rez the defense and score next turn without a second run window.')
      let score = 0.8
      if (money < fullBudget) score = 7.2
      else if (money < 3) score = 6.8
      else if (money < 5) score = 5
      else if (money < creditTarget(x)) score = fortress(x) ? 3 : 3.3
      return plan(score, 'Ice only protects your agenda if you can pay its rez cost.')
    }
    case 'draw': {
      const c = v.corp
      for (let n = 1; n <= Math.min(c.deck, c.clicks - 1); n++)
        if (winningDraw(x, n, c.clicks - n))
          return plan(32, 'Draw the card that completes the win this turn.')
      if (x.rd?.length) {
        if (exposesTop(x, 1)) return skip
        const move = moveTopAgenda(x)
        if (move) return move
      }
      if (setupDamage(x, 'draw')) return plan(12, 'Find a damage operation while the Runner is tagged.')
      if (spendsLastTurns(x, 1)) return skip
      // Lowering the value of a credit lets useful plays go first.
      // Keep a larger reserve before digging blindly through R&D.
      return draw(x, position, hard ? hardReserve : 9)
    }
    case 'score':
      if (f && unsafeArcology(x, f)) return skip
      return plan(40, 'This agenda is ready. Scoring it costs no click.')
    case 'advance':
      return f ? advance(x, f) : skip
    case 'rez':
      return f?.id ? rez(x, position, a, f) : skip
    case 'ability':
      return f?.id ? ability(x, position, a, f) : skip
    case 'expend':
      if (f?.id === 'angelique_garza_correa' && !v.runner.hand.length) return plan(80, damage)
      if (f?.id === 'tree_line' && v.servers.some((s) => s.ice.some((i) => i.id === 'pharos' && counters(i) < 3)))
        return plan(9, 'Reach three advancements on Pharos with a single click.')
      return skip
    case 'purge': {
      // Purging can lift a score lock even without a virus counter. Wait
      // until removing it would open a funded one-turn scoring attempt.
      if (!installed && v.corp.hand.some(isAgenda) && v.rig.some(purgeableScoreLock)) {
        const after = { ...x, v: { ...v, rig: v.rig.filter(t => !purgeableScoreLock(t)) } }
        if (v.corp.hand.some(f => isAgenda(f) && [defaultServer, ...v.servers.filter(remote)]
          .some(s => findScoringLine(after, s, f, true)))) return plan(9.5, acceleration)
      }
      if (x.opponent?.list) return installed || a.emptyPurge ? skip : basicPurge(x)
      if (x.skirmish && !x.easy && !installed && !a.emptyPurge && money >= creditTarget(x) && reopensRemote(x))
        return plan(2, 'Deny more income and cheap runs than three clicks can buy.')
      const conduit = v.rig.find((t) => t.id === 'conduit')
      const count = counters(conduit, 'virus')
      // Once Conduit sees five cards, prefer a purge to more income.
      // A first payable R&D guard and a live scoring line still come first.
      const urgent = x.strategy.shared && count >= 4
      return plan(
        hard && !installed && count >= 3 ? (urgent ? 10.6 : 7.6) : 0,
        'Purge virus counters to reduce the number of R&D cards the Runner can access.',
      )
    }
    case 'trash-resource': {
      // The resource and the Runner's identity can both charge cards.
      // Don't turn a tag into a forced agenda discard.
      if (x.strategy.conserve && a.trashFromHQ && v.corp.hand.filter(t => !isAgenda(t)).length < a.trashFromHQ)
        return skip
      const removal = historicalResource(x, f)
      if (removal) return removal
      // A tag can close a repeatable path around the ice protecting
      // R&D. Check the server the Runner actually runs to get there.
      const via = x.opponent?.list && !f?.suppressed && cardHints[f?.id ?? '']?.alternateAccess
      if (via) {
        const route = x.server(via.from), rd = x.server(via.breach)
        if (route && rd && x.strategy.breach(rd)?.hit && !scoringDefense(x, route, money).stop)
          return plan(11, 'Remove the alternate route into R&D while the Runner is tagged.')
      }
      return plan(hard && money > 5 ? 5.2 : 0, 'Remove the Runner’s income while they are tagged.')
    }
    case 'play': {
      if (!f?.id) return skip
      if (!a.server && unsafeOperation(x, f.id)) return skip
      if (!a.server) return advancedInstallPlay(x, a, f) ?? playOperation(x, f, installed)
      const hosted = hostedInstall(x, a.server, f)
      if (hosted) return hosted
      const site = x.server(a.server) ?? defaultServer
      const cover = coverDeferredScore(x, site, f)
      if (cover) return cover
      const install = corpInstall(x, site, f)
      const c = v.corp, id = c.identity
      const draw = !id.suppressed && cardHints[id.id!]?.firstRemoteDraw
      if (draw && a.server === 'new' && install.score > 0 &&
          v.events?.findLast(e => e.kind === 'turn' || e.kind === 'draw' && e.source === id.id)?.kind !== 'draw') {
        if (c.deck < draw) return skip
        // Prefer replenishing HQ on an otherwise useful install. Don't
        // lure a scoring agenda out of its protected room for the draw.
        if (!isAgenda(f) && c.hand.length <= c.handSize && !spendsLastTurns(x, draw))
          return { ...install, score: install.score + 0.8 * draw }
      }
      return x.intro ? introductoryInstall(x, site, f, install) : install
    }
    default:
      return skip
  }
}

function draw(x: Context, position: ScoringPosition, reserve: number): Plan {
  const { hard, roots } = x
  const { installed, location, fullBudget } = position
  const c = x.v.corp
  const money = c.credits
  if (x.opponent?.list && c.discard.some(isAgenda) && c.hand.some(isAgenda) && c.deck > 2 &&
      c.hand.length < c.handSize && !isAgenda({ uid: '', id: x.rd?.[0] }) &&
      (afterArchives(x, x.server('hq')!)?.win ?? 0) >= 0.25)
    return plan(8, 'Find cover before an Archives steal puts HQ in winning range.')
  if (hard && has(roots, 'anoetic_void') && c.deck > 3 && c.hand.length < c.handSize) {
    const spare = c.hand.filter((t) => !isAgenda(t)).length
    if (location && has(location.root, 'anoetic_void') && money >= fullBudget && spare < 2)
      return plan(10, 'Draw to pay for Anoetic Void without putting an agenda in Archives.')
    if (money >= 5 && spare < 4)
      return plan(7, 'Four spare cards let Anoetic Void stop two runs through the same ice.')
  }
  // An affordable HQ breach can take several agendas at once. Draw for
  // cover and another defense while there's still space, without relying
  // on the next card being safe. Keep immediate scoring and strong ice first.
  if (hard && x.strategy.shared && !installed && money >= 5 && c.deck > 6 && c.hand.length < c.handSize) {
    const r = x.v.runner
    const hq = x.server('hq')
    const risk = hq && x.strategy.breach(hq)
    if (hq && risk && (risk.hit >= 0.75 || risk.win >= 0.5)) {
      const guard = serverDefense(x, hq, money)
      if (!guard.stop && guard.tax <= r.credits && (guard.tax < 4 || x.strategy.multiHQ))
        return plan(7.4, 'Refill HQ to find defenses and make agendas harder to steal.')
    }
  }
  // Once three protected remotes can power Flood, the next bottleneck
  // is an agenda. Leave the last few R&D cards and a slot in HQ intact.
  if (x.strategy.shared && x.strategy.expandRemotes && !installed && !c.hand.some(isAgenda) &&
      money >= 10 && c.deck > 5 && c.hand.length < c.handSize && protectedRemotes(x) >= 3)
    return plan(9.4, 'Draw for a score while the defended remotes are still paying.')
  if (x.strategy.expandRemotes && c.deck >= 4 && c.hand.length <= c.handSize && money >= 4)
    return plan(6, 'Look for the tools to turn established remotes into a score.')
  // Drawing past the hand limit cannot dilute HQ after discard. Dig for
  // a multiaccess answer only if there is a spare card and time to play it.
  if (x.opponent?.list && c.hand.length >= c.handSize) {
    const agendas = c.hand.filter(isAgenda).length
    const canDig = (x.strategy.multiHQ || x.strategy.multiRD) &&
      c.clicks > c.hand.length - c.handSize + 1 && agendas < c.handSize - 1
    if (agendas * 2 >= c.handSize && !canDig) {
      // Once the reserve is full, an idle click can find a defense, a
      // scoring tool or a way to recycle the flood. Leave time to use
      // the draw. With no spare discard, require a reason to risk it.
      if (!installed && money >= reserve && c.deck > 6 && c.clicks > c.hand.length - c.handSize + 1 &&
          !isAgenda({ uid: '', id: x.rd?.[0] }) && digThroughFlood(x, agendas))
        return plan(1.4, 'Find protection or a way to move agendas while a click remains.')
      return skip
    }
  }
  let score = 0
  if (!c.deck) score = -100
  else if (!installed && !c.hand.some(isAgenda) && c.hand.length < c.handSize) score = fortress(x) ? 2.6 : 4.7
  else if (c.hand.length < 3) score = 3.8
  else if (money >= reserve && c.deck > 6 && !isAgenda({ uid: '', id: x.rd?.[0] })) score = 1.4
  return plan(score, 'Look for the next agenda or another way to protect it.')
}

// With no spare discard, compare finding a tool with putting an agenda
// in Archives. After discard, HQ would already offer a certain hit.
function digThroughFlood(x: Context, agendas: number) {
  const { corp: c, runner: r } = x.v
  const pool = remainingDeck(x.v)
  if (!pool || agendas > c.handSize) return false
  const useful = (id: string) => spec({ uid: '', id }).type === 'ice' ||
    corpTraits.fastAdvance.has(id) || !!cardHints[id]?.recycleArchives || !!cardHints[id]?.recycleAdvance
  if (agendas < c.handSize) return Object.keys(pool).some(id => pool[id] && useful(id))
  if (c.discard.some(isAgenda)) return false
  if (x.rd?.[0]) return useful(x.rd[0])
  const guard = scoringDefense(x, x.server('hq')!, c.credits)
  if (guard.stop || guard.tax > r.credits) return false
  let tools = 0, risks = 0
  let prize = Math.max(...c.hand.filter(isAgenda).map(f => stealValue(f.id!, true)))
  for (const [id, n] of Object.entries(pool)) {
    if (!n) continue
    if (isAgenda({ uid: '', id })) {
      risks += n
      prize = Math.max(prize, stealValue(id, true))
    } else if (useful(id)) tools += n
  }
  return tools > risks && (!risks || r.points + 2 * prize < r.goal)
}

function advance(x: Context, f: Face): Plan {
  const { v, easy, hard } = x
  const money = v.corp.credits
  const id = f.id
  if (id === 'vladisibirsk_city_grid' && counters(f) < 2) return plan(8.7, acceleration)
  if (id === 'clearinghouse' && counters(f) <= v.runner.hand.length) return plan(7, damage)
  if (id === 'drago_ivanov' && counters(f) < 2 && has(v.corp.hand, 'end_of_the_line'))
    return plan(8, 'Build up two counters to tag the Runner for End of the Line.')
  if ((id === 'idiosyncresis' || id === 'charlotte_cacador') && !counters(f)) return plan(6.7, economy)
  if (id === 'ubiquitous_vig' && counters(f) < 3) return plan(6.7, economy)
  const hit = cardHints[id!]?.accessDamage
  const baseHit = hit?.perAdvancement && hit.base && spec(f).type === 'asset'
  if (baseHit || hit?.core && hit.perAdvancement) {
    const location = v.servers.find(s => s.root.includes(f))
    if (location && !plausibleDecoy(x, location, f) && !assetCover(x, f, true)) return skip
  }
  if (hit?.core && hit.perAdvancement && counters(f) < 2 && money > hit.cost) return plan(6.8, damage)
  if (id === 'sacrifice_zone_expansion' && !counters(f))
    return plan(16, 'Advance the faceup agenda for income and a counter to threaten another server.')
  if (isAgenda(f)) {
    const scoreNow = canScoreByAdvancing(x, f)
    const location = v.servers.find(s => s.root.includes(f))
    // Avoid identifying a facedown agenda when the following turn already
    // has enough clicks to score, including a possible Seamless Launch.
    const nextTurn = 3 + (easy ? 0 : bonusAdvance(x))
    if (left(f) <= 0) return skip
    // Missing the original window doesn't make a first counter free.
    // Keep an older agenda hidden too if the turn cannot finish it.
    const hidden = x.opponent?.list && v.corp.deck && f.facedown && !counters(f) && left(f) <= 3 &&
      !incomeOnAdvance(x)
    if ((f.installedThisTurn || hidden) && left(f) <= nextTurn && !scoreNow) {
      const next = location && nextScore(x, location, f)
      // A spare click next turn should not displace urgent income or
      // a defense we need this turn, even on the last click.
      return next?.now ? plan(next.wins ? 7 : 4.8,
        'Advance now to score and install the next agenda behind the same ice next turn.') : skip
    }
    if (scoreNow && f.installedThisTurn) return plan(27, 'Finish scoring before the Runner gets a turn.')
    if (
      !scoreNow &&
      location &&
      !serverDefense(x, location, money - 1 + (counters(f) ? 0 : incomeOnAdvance(x))).tax
    )
      return skip
    return plan(
      scoreNow ? 16 : 11,
      'Each basic advance costs one click and one credit. Meet the requirement, then score.',
    )
  }
  if (baseHit && counters(f) < 2)
    return plan(
      counters(f) ? 3.1 : 6.1,
      'Advancing this facedown ambush makes it look like an agenda and increases its damage.',
    )
  if (id === 'pharos' && counters(f) < 3 && money > 6)
    return plan(
      hard && v.servers.some((s) => remote(s) && s.ice.includes(f)) ? 5 : 2.6,
      'At three advancements Pharos becomes much more expensive to break.',
    )
  return historicalAdvance(x, f) ?? skip
}

function rez(x: Context, position: ScoringPosition, a: Action, f: Face): Plan {
  const { v, hard } = x
  const type = spec(f).type
  if (type === 'upgrade') return historicalRez(x, f) ?? rezUpgrade(x, position, f)
  if (type === 'asset') {
    if (spec(f).unique && x.roots.some(t => t.id === f.id && t.rezzed)) return skip
    const value = historicalRez(x, f) ?? rezTurnAsset(x, f) ?? rezAsset(x, position, f)
    const id = v.corp.identity, drain = !id.suppressed && cardHints[id.id!]?.firstRezDrain
    if (drain && !id.turnLimits?.[0]?.used && v.runner.credits && spec(f).subtypes.includes(drain.subtype)) {
      const hit = Math.min(v.runner.credits, drain.credits)
      if (value.score > 0) return { ...value, score: value.score + hit }
      if (!rezPrice(a, f) && !x.roots.some(t => t !== f && t.id === f.id && t.rezzed))
        return plan(6 + hit, 'Use this card to get more out of each click.')
    }
    return value
  }
  if (type !== 'ice' || v.phase !== 'approach-ice' || v.run?.ice !== f.uid) return skip
  if (hard && v.run.server === 'hq' && !v.corp.hand.some(isAgenda) && v.corp.credits < 6 &&
      !x.strategy.hqIncome && !cardHints[v.runSource?.id ?? '']?.alternateAccess)
    return skip
  const site = x.server(v.run.server)
  const fee = rezPrice(a, f)
  if (x.opponent?.list && site && holdWall(x, site, f, fee))
    return plan(-5, 'Save the ice and its rez cost until the remote holds something to defend.')
  // Don't pay to lose the last layer before its first subroutine.
  // A rez trigger or consuming a tool ahead of another layer can matter.
  if (x.opponent?.list && site && fee > 0 && !icePreview[f.id!]?.onRez &&
      v.run.position === 1 && v.actions.some(t => t.kind === 'continue') &&
      removeIce(x, f, site, v.runner.credits)?.cost === 0) return skip
  // If we can only rez one layer, prefer a stop to a cheap break.
  // Quote the inner ice alone so the Runner retains every tool and
  // can still search for a listed breaker. Keep substantial taxes unless the agenda itself is at stake.
  const next = site?.ice[v.run.position - 2]
  if (x.opponent?.list && site && next && !next.rezzed && fee &&
      v.actions.some(t => t.kind === 'continue') && iceEffects(next, site).some(fx => fx?.end === 'run')) {
    const reserve = iceFee(x, next, site)
    if (reserve <= v.corp.credits && reserve > v.corp.credits - fee) {
      const { cost } = planBreak(x, f, site, v.runSource?.id)
      if ((cost < fee || site.root.some(isAgenda)) && cost <= v.runner.credits + (v.run.credits ?? 0) &&
          scoringDefense(x, { ...site, root: [], ice: [next] }, v.corp.credits).stop) return skip
    }
  }
  // A surcharge can strand the very upgrade this ice guards. Keep
  // credits for HQ if this is the last toll and the Runner can pay it.
  if (hard && x.strategy.shared && site && remote(site) && site.root.length === 1 &&
      spec(site.root[0]).type === 'upgrade' && v.corp.hand.some(isAgenda) &&
      v.actions.some(a => a.kind === 'continue')) {
    const gate = site.root[0]
    const reserve = v.actions.find(a => a.kind === 'rez' && a.card === gate.uid)?.creditCost ?? 0
    if (fee > (spec(f).cost ?? 0) && v.corp.credits - fee < reserve &&
        !site.ice.slice(0, v.run.position - 1).some(t => t.rezzed)) {
      const { cost } = planBreak(x, f, site, v.runSource?.id)
      if (cost < fee && cost + (spec(gate).trash ?? Infinity) <= v.runner.credits + (v.run.credits ?? 0)) return skip
    }
  }
  return plan(14, 'Rezzing the approached ice makes the Runner face its subroutines.')
}

function ability(x: Context, position: ScoringPosition, a: Action, f: Face): Plan {
  const { v } = x
  const { installed, location } = position
  const { corp: c, runner: r } = v
  const id = f.id
  const own = v.active === 'corp'
  const historical = historicalAbility(x, a, f)
  if (historical) return historical
  if (spec(f).type === 'asset') return turnAssetAbility(x, f) ?? assetAbility(x, position, a, f)
  if (spec(f).type === 'upgrade') return upgradeAbility(x, f)
  if (id === 'false_lead' && !own && r.clicks === 2 && (tags(x) > 0 || installed)) return plan(18, damage)
  if (id === 'earth_station_sea_headquarters' && v.servers.some((s) => remote(s) && s.ice.length))
    return plan(installed ? 11 : 5.5, 'Make runs against your remote six credits more expensive.')
  const subtype = cardHints[id!]?.trashToStop
  if (subtype) {
    if (v.window !== 'approach-server' || stoppedByUpgrade(x)) return skip
    if (x.hard) return leoStop(x, subtype)
    return !location || location === x.server(v.run?.server) ? plan(15, 'End the run before access.') : skip
  }
  if (id === 'event_horizon' && x.hard && v.window === 'approach-server') {
    if (stoppedByUpgrade(x)) return skip
    // Collect the tax from every layer first. Trade the ice to save a
    // known agenda or deny a last-click breach at match point.
    const server = v.run?.server
    const known = (installed && location?.id === server) || (server === 'archives' && agendasInArchives(x))
    const site = x.server(server)
    const risk = site && x.strategy.breach(site)
    const risky = risk ? risk.win > 0 || risk.hit >= 0.5
      : (server === 'hq' && c.hand.some(isAgenda)) || (server === 'rd' && r.goal - r.points <= 2)
    if (known || (!r.clicks && risky))
      return plan(15, 'Trash Event Horizon to prevent this breach after the Runner has paid for the ice.')
  }
  if (own) {
    // The counter is usable from either score area. Draw before shuffling,
    // so the Corp must be able to take all four cards.
    if (x.opponent?.list && id === 'next_big_thing' && c.deck >= 4) {
      if (c.hand.filter(isAgenda).length >= 2 || centralExposure(x, 'hq').win >= 0.25)
        return plan(10, 'Use the agenda counter to protect the agendas in HQ.')
      if (c.hand.length + 2 <= c.handSize)
        return plan(8, 'Refill HQ and keep the cards that support your next score.')
    }
    if (cardHints[id!]?.installFromTop) {
      if (x.rd?.length && x.m.revealed?.declined === v.turn) return skip
      const holo = x.roots.find(t => t.id === 'the_holo_man')
      // With almost no R&D left, attempt a known score from HQ before
      // spending the install click on a speculative search.
      if (c.deck <= 2 && c.hand.some(isAgenda)) return plan(1, 'Leave the last draws for mandatory draw.')
      if (holo && c.clicks >= 3 && c.credits >= (holo.rezzed ? 5 : 7) &&
          !x.m.installedHQ && !installed)
        return plan(28.5, 'Install from R&D so The Holo Man can place three counters.')
      // Fund the next scoring turn before spending counters on speculative installs.
      return plan(holo && c.credits < (holo.rezzed ? 5 : 7) ? 2 : 8.2,
        'Use the top of R&D to replenish your board.')
    }
    if (id === 'oracle_thinktank')
      return plan(15, 'Spend a tag to remove a point from the Runner’s score area.')
    if (id === 'synapse_global_faster_than_thought')
      return plan(c.credits < 15 ? 8 : 1, economy)
  }
  return skip
}
