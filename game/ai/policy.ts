import { goal } from '../story/setup.ts'
import type { Action, Face } from '../types.ts'
import type { Context } from './context.ts'
import { bankScore, protectCentral } from './corp/tempo.ts'
import { corpPolicy } from './corp/actions.ts'
import { prepareAsset } from './corp/rezAssets.ts'
import { prepareUpgrade } from './corp/rezUpgrades.ts'
import { heistRedraw, runnerRedraw } from './decks.ts'
import { runner } from './runner/actions.ts'
import { prepareRemote, prepareWin, taoSwap } from './runner/plans.ts'
import { has, isAgenda, plan, type Plan, skip, spec } from './shared.ts'
import { choice } from './choices.ts'
import { psiBid } from './psi.ts'
import { varyPlay } from './variation.ts'
import { drawFirst } from './sequencing.ts'
import { keepCover } from './corp/hqCover.ts'
import { coverInsteadOfPurge } from './corp/purge.ts'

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
  const f = x.face(a.card) ?? (a.id ? { uid: '', id: a.id } : undefined)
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

export function rank(x: Context, scores?: Map<string, number>, roll?: number): (Plan & { action: Action }) | undefined {
  if (x.v.psiBid) {
    const bid = psiBid(x, roll)
    if (bid) return bid
  }
  if (x.v.side === 'runner' && (x.v.focus?.id === 'tao_salonga_telepresence_magician' || x.v.focus?.id === 'sipa')) {
    const swap = taoSwap(x)
    if (swap) return swap
  }
  const scorePlay: ScorePlay = x.v.side === 'corp' ? corpPolicy(x) : (a, f) => runner(x, a, f)
  let best: (Plan & { action: Action }) | undefined
  const options: (Plan & { action: Action })[] | undefined = (roll !== undefined || x.opponent?.list) && x.skirmish &&
    x.v.phase === 'action' && x.v.active === x.v.side && !x.v.run ? [] : undefined
  for (const action of x.v.actions) {
    const result = evaluate(x, action, scorePlay)
    scores?.set(action.key, result.score)
    if (options && (x.opponent?.list || action.kind === 'run' || action.kind === 'play') &&
        (result.score >= 0 || (x.opponent?.list && x.v.side === 'runner' && action.kind === 'draw')) && !action.secondary)
      options.push({ action, ...result })
    if (!best || result.score > best.score) best = { action, ...result }
  }
  if (best && roll !== undefined && options && options.length > 1) best = varyPlay(x, best, options, roll)
  if (best && x.v.side === 'corp') {
    const funded = options ? bankScore(x, best, options) : best
    const guarded = options && funded.action.kind === 'purge'
      ? coverInsteadOfPurge(x, funded, options) : protectCentral(x, funded, scorePlay)
    const next = options && guarded === best ? keepCover(x, best, options) ?? drawFirst(x, best, options) : guarded
    const prepared = prepareUpgrade(x, prepareAsset(x, next))
    if (prepared !== best) scores?.set(prepared.action.key, prepared.score)
    return prepared
  }
  if (best && !x.easy) {
    let prepared = prepareRemote(x, prepareWin(x, best))
    if (options && prepared === best) prepared = drawFirst(x, best, options)
    if (prepared !== best) scores?.set(prepared.action.key, prepared.score)
    return prepared
  }
  return best
}
