import { breakCost } from '../../engine/breakPlan.ts'
import { counter } from '../../engine/logMessages.ts'
import { joinMessages, msg } from '../../engine/messages.ts'
import type { Action, CounterCost } from '../../types.ts'

// Numbers are credits, regardless of which bank funds the ability.
export type BreakPayment = { boost: number | CounterCost; breaks: number | CounterCost }
export const splitTemplate = '{0} boost + {1} break'

export function quotedPayment(a: Action, selected: number): BreakPayment | undefined {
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

function amount(value: number | CounterCost) {
  return typeof value === 'number' ? msg('{0}₡', value) : counter(value.count, value.type)
}

export function splitPrice({ boost, breaks }: BreakPayment) {
  return msg(splitTemplate, amount(boost), amount(breaks))
}

export function paymentTotal({ boost, breaks }: BreakPayment) {
  if (typeof boost === 'number' && typeof breaks === 'number') return [boost + breaks]
  return [boost, breaks].filter(part => part !== 0)
}

export function totalPrice(payment: BreakPayment) {
  return joinMessages(paymentTotal(payment).map(amount), ' + ')
}
