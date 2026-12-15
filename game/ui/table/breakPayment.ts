import { breakCost } from '../../engine/breakPlan.ts'
import { counter } from '../../engine/logMessages.ts'
import { joinMessages, msg } from '../../engine/messages.ts'
import type { Action, BoardEvent, CounterCost } from '../../types.ts'

// A silent boost shares a cursor with the preceding caption. New
// recordings identify the actual payment, including after a reaction.
export function boostOwner(event: Extract<BoardEvent, { kind: 'run' }>) {
  if (event.boost?.paymentAt) return event.boost.paymentAt
  if (event.cause?.kind === 'entry') return event.cause.at
  if (!event.cause) return event.at // earlier recordings used the paid activation's ordinal
}

// Numbers are credits, regardless of which bank funds the ability.
export type BreakAmount = number | CounterCost | { type: 'grip'; count: number; gain: number }
export type BreakPayment = { boost: BreakAmount; breaks: number | CounterCost }
export const splitTemplate = '{0} boost + {1} break'

export function quotedPayment(a: Action, selected: number): BreakPayment | undefined {
  if (a.gripBreak && a.gripPump) {
    const q = a.gripBreak
    const breaks = breakCost(q, selected || q.eligible.length).breakCounter
    if (breaks) return { boost: { type: 'grip', count: q.cards, gain: q.cards * a.gripPump }, breaks }
  }
  const q = selected ? a.breakQuote : undefined
  if (q?.otherCost || q?.otherCostMessage || q?.clicks) return
  const cost = q && breakCost(q, selected)
  const { counterBoost, breakCounter } = cost ?? a
  const spend = q ? q.boost : a.boostCredits
  const total = cost?.credits ?? a.creditCost
  if (total == null) return
  if (counterBoost) return { boost: counterBoost, breaks: total }
  if (!spend || spend > total) return
  return { boost: spend, breaks: breakCounter ?? total - spend }
}

export function trashGrip(n: number) {
  return n === 1 ? msg('Trash a card from the grip') : msg('Trash {0} cards from your grip', n)
}

function amount(value: BreakAmount) {
  return typeof value === 'number' ? msg('{0}₡', value)
    : value.type === 'grip' ? trashGrip(value.count) : counter(value.count, value.type)
}

export function splitPrice({ boost, breaks }: BreakPayment) {
  if (typeof boost !== 'number' && boost.type === 'grip')
    return joinMessages([amount(boost), msg('+{0} strength', boost.gain), msg('Break'), amount(breaks)])
  return msg(splitTemplate, amount(boost), amount(breaks))
}

export function paymentTotal({ boost, breaks }: BreakPayment) {
  if (typeof boost === 'number' && typeof breaks === 'number') return [boost + breaks]
  return [boost, breaks].filter(part => part !== 0)
}

export function totalPrice(payment: BreakPayment) {
  return joinMessages(paymentTotal(payment).map(amount), ' + ')
}
