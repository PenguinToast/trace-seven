import { cardPaymentMessage } from '../../engine/gameplayMessages.ts'
import { breakCost } from '../../engine/breakPlan.ts'
import { counter } from '../../engine/logMessages.ts'
import { joinMessages, msg, type Message } from '../../engine/messages.ts'
import type { Action, CounterCost } from '../../types.ts'

export function trashesBreaker(a: Action) {
  if (a.breakQuote?.cardPayment) return a.breakQuote.cardPayment.kind === 'trashSelf'
  return a.breakQuote?.trashSelf || a.abilityMode === 'trash'
}

// Keep the two instructions distinct. Each can have several cost components.
// Both a quote and a receipt go through the same display arithmetic.
type Grip = { type: 'grip'; count: number; gain: number }
export type BreakAmount = number | CounterCost | Grip
export type BreakPayment = { boost: BreakAmount[]; breaks: BreakAmount[] }
export const splitTemplate = '{0} boost + {1} break'

function components(credits: number, extra?: CounterCost | Grip): BreakAmount[] {
  return extra ? credits ? [credits, extra] : [extra] : [credits]
}

export function phaseCosts(boost: number, breaks: number, strength?: CounterCost | Grip, payment?: CounterCost): BreakPayment {
  return { boost: components(boost, strength), breaks: components(breaks, payment) }
}

// The board, command labels and panel consume one selection. Only a
// purchase that includes strength needs a second line explaining the split.
type BreakQuoteDisplay = { price?: Message; parts: BreakAmount[]; payment?: BreakPayment }

function combined(payment: BreakPayment): BreakQuoteDisplay {
  const parts = paymentTotal(payment)
  return { parts, price: amounts(parts), payment }
}

export function quotedBreak(a: Action, selected = 0): BreakQuoteDisplay {
  const grip = a.gripBreak
  if (grip && a.gripPump) {
    const cost = breakCost(grip, selected || grip.eligible.length)
    return combined(phaseCosts(0, cost.credits, { type: 'grip', count: grip.cards, gain: grip.cards * a.gripPump }, cost.breakCounter))
  }
  const q = selected ? a.breakQuote : undefined
  if (q?.otherCostMessage) return { parts: [], price: q.otherCostMessage }
  if (q?.otherCost) return { parts: [], price: msg('@legacy', q.otherCost) }
  const cost = q && breakCost(q, selected)
  const clicks = cost?.clicks
  // Bioroid quotes lose clicks per activation. Recalculate the total for
  // the selected rows, leaving other actions' click prices untouched.
  if (clicks) return { parts: [], price: msg(clicks === 1 ? 'Lose {0} click' : 'Lose {0} clicks', clicks) }
  const { counterBoost, breakCounter } = cost ?? a
  const boost = q ? q.boost : a.boostCredits ?? 0
  const total = cost?.credits ?? a.creditCost
  if (total == null && !counterBoost && !breakCounter) return { parts: [] }
  if ((boost || counterBoost) && boost <= (total ?? 0))
    return combined(phaseCosts(boost, (total ?? 0) - boost, counterBoost, breakCounter))
  const parts = components(total ?? 0, breakCounter)
  return { parts, price: amounts(parts) }
}

export function trashGrip(n: number) {
  return cardPaymentMessage({ kind: 'trashGrip', count: n })
}

function amount(value: BreakAmount) {
  return typeof value === 'number' ? msg('{0}₡', value)
    : value.type === 'grip' ? trashGrip(value.count) : counter(value.count, value.type)
}

export function amounts(parts: BreakAmount[]) {
  return joinMessages(parts.map(amount), ' + ')
}

export function splitPrice({ boost, breaks }: BreakPayment) {
  const first = boost[0]
  if (typeof first !== 'number' && first.type === 'grip')
    return joinMessages([amounts(boost), msg('+{0} strength', first.gain), msg('Break'), amounts(breaks)])
  if (boost.length > 1 || breaks.length > 1)
    return joinMessages([joinMessages([msg('Strength'), amounts(boost)], ' '), joinMessages([msg('Break'), amounts(breaks)], ' ')])
  return msg(splitTemplate, amounts(boost), amounts(breaks))
}

export function paymentTotal({ boost, breaks }: BreakPayment) {
  const parts = [...boost, ...breaks]
  const credits = parts.reduce<number>((n, part) => typeof part === 'number' ? n + part : n, 0)
  const total: BreakAmount[] = parts.filter(part => typeof part !== 'number')
  if (credits || !total.length) total.splice(parts.findIndex(part => typeof part === 'number'), 0, credits)
  return total
}

export function totalPrice(payment: BreakPayment) {
  return amounts(paymentTotal(payment))
}
