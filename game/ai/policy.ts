import { economySearch } from './runner/economySearch.ts'
import { rezPressure } from './runner/rezPressure.ts'
import { runSequence } from './runner/runSequence.ts'
import { rigHorizon } from './runner/rigHorizon.ts'
import { scoreDiscovery } from './corp/scoreDiscovery.ts'
import { fundedDefense } from './corp/fundedDefense.ts'
import { corpDiscovery } from './corp/discovery.ts'
import { damageDiscovery } from './corp/damageDiscovery.ts'
import { runnerDiscovery } from './runner/discovery.ts'
import { boundaryAnswer, installAnswer } from './intent.ts'
import { traceBid } from './trace.ts'
import { historicalPrevention } from './historicalDamage.ts'
import { goal } from '../story/setup.ts'
import type { Action, Face } from '../types.ts'
import type { Context } from './context.ts'
import { type Judgment, record } from './judgment.ts'
import { planScores } from './corp/horizon.ts'
import { diagnosticsScore } from './corp/diagnostics.ts'
import { bankScore, protectCentral } from './corp/tempo.ts'
import { nextWindow } from './corp/nextWindow.ts'
import { corpPolicy } from './corp/actions.ts'
import { prepareAsset } from './corp/rezAssets.ts'
import { prepareUpgrade } from './corp/rezUpgrades.ts'
import { heistRedraw, runnerRedraw } from './decks.ts'
import { runner } from './runner/actions.ts'
import { prepareRemote, prepareWin, taoSwap } from './runner/plans.ts'
import { efficientClick, priceSetup } from './runner/payout.ts'
import { has, isAgenda, plan, type Pick, type Plan, skip, spec } from './shared.ts'
import { choice } from './choices.ts'
import { repeatableSwap } from './iceSwap.ts'
import { psiBid } from './psi.ts'
import { varyPlay } from './variation.ts'
import { drawFirst } from './sequencing.ts'
import { keepCover } from './corp/hqCover.ts'
import { coverInsteadOfPurge } from './corp/purge.ts'
import { preparePurge } from './corp/preparePurge.ts'
import { tagPlanning } from './corp/tagPlanning.ts'
import { glacierPlan } from './corp/glacierPlan.ts'
import { grinder } from './corp/grinder.ts'
import { assetPlan } from './corp/assetPlan.ts'
import { comboTurn } from './runner/combos.ts'
import { caissaPlan } from './runner/caissa.ts'
import { enginePlan } from './runner/enginePlan.ts'
import { miniFactions } from './runner/miniFactions.ts'
import { comboPlan } from './corp/comboPlan.ts'
import { weylandPlan } from './corp/weylandPlan.ts'

type ScorePlay = (a: Action, f?: Face) => Plan

function evaluate(x: Context, a: Action, scorePlay: ScorePlay): Plan {
  if (a.kind === 'play' && a.secondary) return plan(-100, 'Save this card until it has a useful target.')
  if (a.playWarningMessage && (a.pickPurpose === 'run' || a.runTargets?.length === 0)) return skip
  const { v } = x
  if (a.dynamic === 'pump' && a.secondary && v.phase !== 'encounter-ice') return skip
  // Answer at the actual trigger, after both seats finish their paid plays.
  // Keep the normal action menu and paid plays that already stop Smart.
  if (v.earlyChoice && (v.phase === 'action' || v.phase === 'choice' && v.window) &&
      (a.earlyAnswer || (v.phase !== 'action' && !v.pause && a.kind !== 'continue'))) return skip
  // The combined prompt exposes abilities Smart would've passed, including
  // boosts that expire immediately. Keep Architect's movement choices stable.
  if (v.movementChoice && v.phase === 'movement' && !v.window && a.kind !== 'continue' && a.kind !== 'jack-out')
    return skip
  const prevention = historicalPrevention(x, a)
  if (prevention) return prevention
  const f = x.face(a.card) ?? (a.id ? { uid: '', id: a.id } : undefined)
  if (!f?.selected && installAnswer(x, a))
    return plan(200, 'Stop the dangerous subroutines using the available counters or credits.')
  if (boundaryAnswer(x, a)) return plan(200, 'Use the optional effect this card offers.')
  if (!v.mission && !v.heist) {
    const tactic = v.side === 'corp'
      ? diagnosticsScore(x, a, f) ?? tagPlanning(x, a, f) ?? grinder(x, a, f) ?? weylandPlan(x, a, f) ??
        glacierPlan(x, a, f) ?? comboPlan(x, a, f) ?? assetPlan(x, a, f) ?? fundedDefense(x, a, f)
      : comboTurn(x, a, f) ?? caissaPlan(x, a, f) ?? miniFactions(x, a, f) ?? enginePlan(x, a, f)
    if (tactic) return tactic
  }
  if (v.heist?.centralRuns?.length === 3 && v.runner.scored.filter(f => f.id === 'jeitinho').length === 2) {
    if (a.kind === 'play' && f?.id === 'jeitinho')
      return plan(75, 'Install Jeitinho before turn end to score your third copy and win.')
    if (a.kind === 'end-turn' && has(v.rig, 'jeitinho'))
      return plan(90, 'End your turn and score your third Jeitinho to win.')
  }
  switch (a.kind) {
    case 'end-turn':
      if (
        v.side === 'runner' &&
        v.mission?.id === 'license' &&
        v.mission.progress[1] &&
        !v.runner.tags &&
        v.runner.points >= goal.license
      )
        return plan(50, 'End your turn untagged to complete this objective.')
      return plan(0, 'Continue to the next decision without spending anything else.')
    case 'keep':
    case 'mulligan': {
      const hand = v[v.side].hand
      if (v.side === 'runner' && (v.heist?.edition ?? 0) >= 14) {
        const { redraw, reason } = heistRedraw(v)
        return plan((a.kind === 'mulligan') === redraw ? 8 : 0, reason)
      }
      if (v.heist?.centralRuns && has(hand, 'jeitinho'))
        return plan(a.kind === 'keep' ? 8 : 0, 'Keep Jeitinho for an early run on all three centrals.')
      if (
        v.side === 'corp' &&
        v.mission &&
        v.servers.some((s) => s.ice.length) &&
        hand.some(isAgenda) &&
        has(hand, 'hedge_fund')
      )
        return plan(
          a.kind === 'keep' ? 8 : 0,
          'You have ice in play and enough income to protect your scoring attempt.',
        )
      const redraw =
        v.side === 'corp'
          ? !hand.some((t) => spec(t)?.type === 'ice') || hand.filter(isAgenda).length >= 3
          : runnerRedraw(v)
      return plan(
        (a.kind === 'mulligan') === (!x.easy && redraw) ? 8 : 0,
        v.side === 'corp'
          ? 'Look for ice and enough money to protect a server.'
          : 'Look for early income before investing in breakers.',
      )
    }
    case 'choice':
    case 'select':
    case 'discard':
      return choice(x, a, f)
    case 'start-turn':
    case 'continue':
    case 'pass':
    case 'end-phase-12':
    case 'unbroken-subroutines':
    case 'start-next-phase':
      return plan(0, 'Continue to the next decision without spending anything else.')
    case 'undo':
    case 'concede':
    case 'hold':
      return plan(-10000, 'Leave this match decision to the player.')
    default:
      return scorePlay(a, f)
  }
}

export function rank(x: Context, scores?: Map<string, number>, roll?: number, review?: Judgment): Pick | undefined {
  if (x.v.traceBid) {
    const bid = traceBid(x)
    if (bid) return record(review, 'trace', bid)
  }
  if (x.v.psiBid) {
    const bid = psiBid(x, roll)
    if (bid) return record(review, 'psi', bid)
  }
  const swap = repeatableSwap(x)
  if (swap) return record(review, 'ice swap', swap)
  if (x.v.side === 'runner' && (x.v.focus?.id === 'tao_salonga_telepresence_magician' || x.v.focus?.id === 'sipa')) {
    const swap = taoSwap(x)
    if (swap) return record(review, 'ice swap', swap)
  }
  const scorePlay: ScorePlay = x.v.side === 'corp' ? corpPolicy(x) : (a, f) => runner(x, a, f)
  let best: Pick | undefined
  const options: Pick[] | undefined = (roll !== undefined || x.opponent?.list) && x.skirmish &&
    x.v.phase === 'action' && x.v.active === x.v.side && !x.v.run ? [] : undefined
  for (const action of x.v.actions) {
    const value = evaluate(x, action, scorePlay)
    const result = x.v.side === 'runner' ? priceSetup(x, action, value) : value
    scores?.set(action.key, result.score)
    review?.menu.push({ action, ...result })
    if (options && (x.opponent?.list || action.kind === 'run' || action.kind === 'play') &&
        (result.score >= 0 || (x.opponent?.list && x.v.side === 'runner' && action.kind === 'draw')) && !action.secondary)
      options.push({ action, ...result })
    if (!best || result.score > best.score) best = { action, ...result }
  }
  if (!best) return
  record(review, 'menu', best)
  if (roll !== undefined && options && options.length > 1)
    best = record(review, 'variation', varyPlay(x, best, options, roll))
  let prepared = x.v.side === 'corp' ? corpDecision(x, best, options, scorePlay, review)
    : x.easy ? best : runnerDecision(x, best, options, review)
  if (!x.easy && x.v.phase === 'action' && x.v.active === x.v.side && !x.v.run) {
    if (x.hard && x.skirmish)
      prepared = record(review, 'effect search', x.v.side === 'runner'
        ? runnerDiscovery(x, prepared) : corpDiscovery(x, prepared))
    // Medium and hints can also combine concrete offers. They do
    // not speculate about cards that a future draw might provide.
    else if (x.v.side === 'corp' && !x.v.mission && !x.v.heist)
      prepared = record(review, 'effect search', scoreDiscovery(x, damageDiscovery(x, prepared)))
  }
  if (options && x.v.side === 'runner' && x.opponent?.list) {
    prepared = record(review, 'rez pressure', rezPressure(x, prepared))
    prepared = record(review, 'breaker preparation', rigHorizon(x, prepared, options))
    if (prepared === best)
      prepared = record(review, 'income search', economySearch(x, prepared, options))
    if (prepared.coverage && prepared.action.kind === 'credit' && prepared.nextTurn)
      prepared = record(review, 'funding', efficientClick(x, prepared, options, true))
  }
  if (x.opponent?.list && x.v.side === 'runner')
    prepared = record(review, 'run sequence', runSequence(x, prepared, options))
  if (prepared !== best) scores?.set(prepared.action.key, prepared.score)
  return prepared
}

function corpDecision(x: Context, best: Pick, options: Pick[] | undefined, evaluate: ScorePlay, review?: Judgment) {
  let pick = best
  if (options) {
    pick = record(review, 'score from HQ', bankScore(x, best, options))
    if (pick === best) pick = record(review, 'scoring schedule', planScores(x, pick, options, review?.scoring))
  }
  pick = record(review, 'central defense', options && pick.action.kind === 'purge'
    ? coverInsteadOfPurge(x, pick, options) : protectCentral(x, pick, evaluate))
  if (options && pick === best) {
    const cover = keepCover(x, best, options)
    pick = cover ? record(review, 'HQ cover', cover) : record(review, 'draw first', drawFirst(x, best, options))
  }
  if (options && pick === best)
    pick = record(review, 'next score', nextWindow(x, best, options, review?.nextScore))
  pick = record(review, 'asset timing', prepareAsset(x, pick))
  pick = record(review, 'upgrade timing', prepareUpgrade(x, pick))
  return record(review, 'purge timing', preparePurge(x, pick))
}

function runnerDecision(x: Context, best: Pick, options: Pick[] | undefined, review?: Judgment) {
  let pick = record(review, 'winning run', prepareWin(x, best))
  pick = record(review, 'remote preparation', prepareRemote(x, pick))
  if (options && pick.action.kind === 'credit') pick = record(review, 'funding', efficientClick(x, pick, options, pick === best))
  if (options && pick === best) pick = record(review, 'draw first', drawFirst(x, best, options))
  if (options && pick.action.kind === 'draw') pick = record(review, 'funding', efficientClick(x, pick, options))
  return pick
}
