import type { Match } from './engine.ts'
import { canBreak } from './engine/breakPlan.ts'
import type { BoardPlan } from './protocol.ts'
import type { Action, BreakQuote, MovePlan, View } from './types.ts'
import { InvalidPick } from './engine/errors.ts'

export function gripBreakProblem(view: View, first: Action | undefined, { ice, subs, cards }: NonNullable<BoardPlan['gripBreak']>) {
  const hand = view.runner.hand
  if (!first?.gripPump || !cards.length || cards.length > hand.length || new Set(cards).size !== cards.length ||
      !cards.every(uid => hand.some(p => p.uid === uid))) return 'Invalid card selection'
  if (!subs.length) return ice === undefined && cards.length === 1 ? undefined : 'Invalid card selection'
  const quote = first.gripBreak
  if (view.window !== 'encounter-ice' || !ice || view.run?.ice !== ice || quote?.ice !== ice ||
      !quote.breakCounter || quote.cards !== cards.length || !canBreak(quote, subs) ||
      !subs.every((n, i) => !i || n > subs[i - 1])) return 'Invalid selection of subroutines'
}

function* trashForStrength(game: Match, pump: Action, uid: string) {
  yield { key: pump.key }
  const { choice } = game.decisionState()
  if (choice.card !== pump.id || choice.choose !== 'grip-card-for-strength') return false
  const picker = game.project('runner', false, false)
  const pick = picker.actions.find(a => a.pickPurpose === 'trash' && a.card === uid)
  if (!pick || picker.focus?.uid !== pump.card) return false
  yield { key: pick.key }
  return true
}

// Each yield is an ordinary recorded decision. Keep unspent cards private
// and abandon the rest of the shortcut whenever another choice intervenes.
export function* gripBreakMoves(
  game: Match, key: string, { ice, subs, cards }: NonNullable<BoardPlan['gripBreak']>,
): Generator<{ key: string; plan?: MovePlan }> {
  // Keep the ordinary response key so a Corp hold still takes priority.
  // Only an immediate payment prompt can consume the Runner's chosen copy.
  const responding = key.startsWith('respond/')
  let next = game.project('runner', false, responding)
  const first = (responding ? next.responses : next.actions)?.find(a => a.key === key)
  const source = game.rig.find(p => p.uid === first?.card)
  const problem = gripBreakProblem(next, first, { ice, subs, cards })
  if (problem || !first || !source) throw new InvalidPick(problem ?? 'Invalid card selection')

  if (!subs.length) {
    yield* trashForStrength(game, first, cards[0])
    return
  }

  const run = game.run
  const target = run?.ice
  const quote = first.gripBreak
  if (!run || !target || ice !== target.uid || !quote?.breakCounter) throw new InvalidPick('Invalid selection of subroutines')

  const cost = quote.breakCounter
  const rows = subs.map(i => run.subs[i])
  const matches = (q: BreakQuote) => q.ice === ice && canBreak(q, subs) &&
    q.per === quote.per && q.breakCounter?.type === cost.type && q.breakCounter.count === cost.count &&
    !q.boost && !q.price && !q.clicks && !q.otherCost && !q.otherCostMessage && !q.counterBoost
  let pump = first
  for (const [i, uid] of cards.entries()) {
    if (i) {
      const again = next.actions.find(a => a.card === source.uid && a.gripPump === first.gripPump &&
        a.gripBreak?.cards === cards.length - i && matches(a.gripBreak))
      if (!again || !cards.slice(i).every(id => game.runner.hand.some(p => p.uid === id))) return
      pump = again
    }
    if (!(yield* trashForStrength(game, pump, uid))) return
    next = game.project('runner', false, false)
    if (next.window !== 'encounter-ice' || game.run !== run || run.ice !== target ||
        !source.faceup || source.zone !== 'installed' || source.id !== first.id ||
        !target.rezzed || !target.installedOrEncountered || run.ended || run.flags.redirected || run.flags.bypass ||
        subs.some((index, j) => run.subs[index] !== rows[j] || rows[j].broken || rows[j].fired)) return
  }

  const selected = next.actions.find(a => a.card === source.uid && a.breakQuote && matches(a.breakQuote))
  if (selected) yield { key: selected.key, plan: { breakPlan: { ice, subs } } }
  // A one-row encounter has no selection menu.
  else if (run.subs.length === 1) {
    const full = next.actions.find(a => a.card === source.uid && a.dynamic === 'auto-pump-and-break' &&
      !a.creditCost && !a.clickCost && !a.counterBoost &&
      a.breakCounter?.type === cost.type && a.breakCounter.count === cost.count)
    if (full) yield { key: full.key }
  }
}
