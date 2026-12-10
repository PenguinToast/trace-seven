import type { Match } from '../engine.ts'
import { canBreak } from '../engine/breakPlan.ts'
import type { BoardPlan } from '../protocol.ts'
import type { Action, BreakQuote, MovePlan } from '../types.ts'
import { check } from './validation.ts'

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
  check(first?.gripPump && source && cards.length && cards.length <= game.runner.hand.length &&
    new Set(cards).size === cards.length && cards.every(uid => game.runner.hand.some(p => p.uid === uid)),
    'Invalid card selection')

  if (!subs.length) {
    check(ice === undefined && cards.length === 1, 'Invalid card selection')
    yield* trashForStrength(game, first, cards[0])
    return
  }

  const run = game.run
  const target = run?.ice
  const quote = first.gripBreak
  check(next.window === 'encounter-ice' && run && target && ice === target.uid && quote?.ice === ice &&
    quote.breakCounter && quote.cards === cards.length && canBreak(quote, subs) &&
    subs.every((i, j) => !j || i > subs[j - 1]), 'Invalid selection of subroutines')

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
        !target.rezzed || target.zone !== 'installed' || run.ended || run.flags.redirected || run.flags.bypass ||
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
