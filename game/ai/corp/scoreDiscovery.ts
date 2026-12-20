import { cardHints } from '../../registry.ts'
import type { Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { budget, resources } from '../resources.ts'
import { search, type Budget, type Move } from '../search.ts'
import { counters, isAgenda, left, plan, spec, type Pick } from '../shared.ts'
import { overadvancePoints, scoringPoints, scoreReward } from './scoring.ts'
import { type Progress, scoreSteps } from './scoreSteps.ts'
import { tagSteps } from './tagSteps.ts'
import { actionType } from './mirrormorph.ts'

type State = Budget & Progress & { distinct?: string[]; reward?: 'action' | 'gain' }

function distinctReward(x: Context) {
  const id = x.v.corp.identity
  const rule = !id.suppressed && cardHints[id.id!]?.distinctReward
  const taken = x.m.mirrorActions
  if (rule && taken && taken.length < rule.actions && new Set(taken).size === taken.length)
    return { ...rule, taken }
}

// Distinguish action *types*, not copies of operations or clicks spent.
// Both outcomes are available only after paying the third action. The
// click branch must take a new action immediately, even with spare clicks.
function withReward(x: Context, start: State, moves: Move<State>[]) {
  const rule = distinctReward(x)
  if (!rule) return moves
  start.distinct = rule.taken
  return moves.map(move => {
    const kind = move.action ? actionType(move.action) :
      move.label === 'advance' ? 'advance' :
      spec(x.face(move.source))?.type === 'operation' ? 'operation' : undefined
    return { ...move, resolve(before: State, paid: State) {
      const previous = before.distinct
      if (!previous) return [paid]
      if (before.reward === 'action') {
        if (paid.next || !kind || previous.includes(kind)) return []
        return [{ ...paid, distinct: undefined }]
      }
      if (paid.next || kind && previous.includes(kind)) return [{ ...paid, distinct: undefined }]
      if (!kind) return [paid]
      const distinct = [...previous, kind].sort()
      if (distinct.length < rule.actions) return [{ ...paid, distinct }]
      return [
        { ...paid, distinct, reward: 'action' as const, clicks: paid.clicks + rule.clicks },
        { ...paid, distinct: undefined, reward: 'gain' as const, credits: paid.credits + rule.credits },
      ]
    } }
  })
}

// Construct a problem per agenda. There is no list of compatible pairs:
// a click can pay for an operation, a counter can replace a click, and
// effects that prohibit basic advancement still allow placing counters.
function scoreLine(x: Context, target: Face, best: Pick, income: Move<State>[], probe: boolean) {
  const { actions, corp: c } = x.v
  const installing = c.hand.includes(target), need = left(target)
  if (need < 1) return
  const hint = cardHints[target.id!]
  const base = scoringPoints(x, target)
  const payoff = hint?.giveTags && !x.v.runner.tags && x.v.runner.credits >= 4 &&
    c.hand.find(t => cardHints[t.id!]?.drainTaggedCredits)
  if (best.score >= 27 && !payoff && !hint?.overadvancePoints && !hint?.taggedScoreBonus && c.points + base < c.goal) return
  const steps = scoreSteps<State>(x, target)
  if (!steps) return
  const { progress, moves } = steps
  if ((hint?.taggedScoreBonus || c.hand.some(f => cardHints[f.id!]?.placeCounters?.amount === 'payUpToTags')) &&
      !x.v.rig.some(f => !f.suppressed && !f.facedown && cardHints[f.id!]?.beforeTag))
    moves.push(...tagSteps<State>(x))
  const start: State = { ...budget(x), ...progress }

  // Compare an exposed install with banking in HQ for a fast score.
  // Never predict a tag surviving, an unseen draw, or a conditional play
  // after the Runner's reply. Only income can precede the turn boundary.
  const expose = best.action.kind === 'play' && best.action.card === target.uid && best.score < 15
  const bank = best.score < 3 && (best.action.kind === 'draw' || best.action.kind === 'credit')
  const credit = actions.find(a => a.kind === 'credit')
  const wait = installing && c.deck > 0 && (expose || bank || probe) && c.hand.length <= c.handSize &&
    !cardHints[target.id!]?.advancement
  if (wait) moves.push({ label: 'next turn', action: credit, step(s) {
    if (s.next || s.installed || s.clicks && !credit || s.spent || s.tags !== start.tags || s.drawn >= c.deck || s.grip > c.handSize ||
        !probe && s.credits + s.clicks <= start.credits) return
    const extra = c.scored.reduce((sum, f) => sum + (f.suppressed ? 0 : cardHints[f.id!]?.scoredClicks ?? 0), 0)
    return { ...s, next: true, credits: s.credits + s.clicks, locked: false, clicks: 3 + extra, grip: s.grip + 1, drawn: s.drawn + 1 }
  } })
  for (const move of income) {
    const hint = cardHints[move.label]
    if (!wait || !(hint?.conditionalPlay || hint?.incomeFromGrip)) moves.push(move)
    else moves.push({ ...move, step: s => s.next ? undefined : move.step(s) })
  }
  const creditLimit = !c.identity.suppressed && cardHints[c.identity.id!]?.handSizeFromCredits
  const benefit = scoreReward(x, target)
  const line = search(start, withReward(x, start, moves), s => {
    if (!s.installed || s.need > 0 || s.reward === 'action' && s.distinct) return
    const bonus = s.tags && !start.tags ? hint?.taggedScoreBonus ?? 0 : 0
    const points = base + bonus + overadvancePoints(target, counters(target) + (s.added ?? 0)) -
      overadvancePoints(target, counters(target))
    const win = c.points + points >= c.goal
    if (!win && creditLimit && c.deck > 2 && s.credits + c.handSize - c.credits < Math.max(4, s.grip)) return
    const cost = c.credits - s.credits + (start.grip + s.drawn - s.grip) + 4 * s.spent +
      (s.powerSpent ?? 0) + 4 * (s.trashedIce ?? 0) - 2 * s.clicks
    const drain = payoff && s.clicks && s.credits >= (spec(payoff).cost ?? 0)
    const reward = Number(!!hint?.agendaAction?.advance) + (drain ? 4 : 0) + benefit
    return (s.next ? 14 : win ? 59 : 27 + points + reward) - Math.max(-16, Math.min(24, cost)) / 32
  }, probe ? 64 : undefined)
  if (!line || !probe && !steps.discount && !line.state.reward && !line.path.some(label => {
    const hint = cardHints[label]
    return hint?.placeCounters || hint?.agendaAction || hint?.gainClicks || hint?.localScoreDiscount
  })) return
  return line
}

export function scoreDiscovery(x: Context, best: Pick, probe = false): Pick {
  const c = x.v.corp
  if (best.action.kind === 'score' || best.score >= 45 || x.m.cannotScore) return best
  const accelerates = (f: Face) => cardHints[f.id!]?.placeCounters || cardHints[f.id!]?.gainClicks
  const rule = distinctReward(x)
  if (!probe && !rule && !c.hand.some(accelerates) && !x.roots.some(f => cardHints[f.id!]?.localScoreDiscount) &&
      !c.scored.some(f => cardHints[f.id!]?.agendaAction && counters(f, 'agenda'))) return best
  const installed = x.roots.filter(isAgenda)
  // Until target selection is unambiguous, leave multi-agenda board
  // decisions to the policy that also ranks the ensuing placement prompts.
  if (installed.length > 1) return best
  const targets = installed.length ? installed : c.hand.filter(isAgenda)
  if (!targets.length) return best
  const income = resources<State>(x)
  let pick = best
  const tried = new Set<string>()
  for (const f of targets) {
    if (tried.has(f.id!) || !spec(f).points) continue
    tried.add(f.id!)
    const line = scoreLine(x, f, best, income, probe)
    if (!line || line.value <= pick.score) continue
    pick = { action: line.action, ...(probe && { sources: line.sources, nextTurn: line.state.next }), sequence: [...line.path, 'score ' + f.id],
      ...(actionType(line.action) && rule && rule.taken.length === rule.actions - 1 && { distinctMode: line.state.reward }),
      ...plan(line.value, line.state.next ? 'Keep the agenda in HQ for a score with a fresh set of clicks.'
        : 'Finish scoring before the Runner gets a turn.') }
  }
  return pick.action === best.action && !pick.distinctMode ? best : pick
}
