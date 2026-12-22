// Synchronous numeric ABI with rust/engine/src/breakers/mod.rs. Evaluate
// card callbacks before borrowing the scratch buffer. Copy results before
// another command. Infinity is an absent limit and -1 an absent amount.
import type { ManualBreak, Run } from './api.ts'
import type { BreakQuote } from '../types.ts'
import { nativeBreakers } from './native.ts'

const commands = { plan: 1, activate: 2, limits: 3, offer: 4, available: 5, select: 6, cost: 7, resolve: 8, target: 9 }
const scratch = nativeBreakers && new Float64Array(128)
function buffer(length: number) {
  return scratch && length <= scratch.length ? scratch : new Float64Array(length)
}
function run(op: keyof typeof commands, words: Float64Array, length: number) {
  if (nativeBreakers!(commands[op], words, length)) throw Error('Invalid break command ' + op)
}
function rows(words: Float64Array, start: number, subs: Run['subs'], endOnly = false) {
  for (let i = 0; i < subs.length; i++) {
    const s = subs[i]
    words[start + i] = (s.native ? 1 : 0) | (s.broken ? 2 : 0) | (s.fired ? 4 : 0) |
      (endOnly && /^End the run\.?$/i.test(s.label) ? 8 : 0)
  }
}

export function nativeLimits(subs: Run['subs'], cap: number, runCap: number | undefined,
  encounterCap: number | undefined, gripPerRow: number | undefined, hand: number, restricted: boolean, printedOnly: boolean) {
  const length = 6 + subs.length
  const words = buffer(length)
  words.set([cap, runCap ?? Infinity, encounterCap ?? Infinity, gripPerRow ?? 0, hand, +restricted])
  rows(words, 6, subs)
  run('limits', words, length)
  return words[printedOnly ? 0 : 1]
}

export function nativeOffer(ice: string, subs: Run['subs'], printed: number, max: number,
  affordable: number, boost: number, price: number, per: number, clicks?: number): BreakQuote {
  const length = 4 + subs.length
  const words = buffer(length)
  words[0] = printed
  words[1] = max
  words[2] = affordable
  words[3] = per
  rows(words, 4, subs)
  run('offer', words, length)
  const eligible: number[] = [], native = words[0] ? [] as number[] : undefined
  for (let i = 0; i < subs.length; i++) {
    const mask = words[4 + i]
    if (mask) eligible.push(i)
    if (mask === 2) native?.push(i)
  }
  const quote: BreakQuote = { ice, eligible, boost, price, per, ...(clicks ? { clicks } : {}), max: words[1] }
  if (native) {
    quote.native = native
    quote.nativeLimit = printed
  }
  return quote
}

export function nativeAvailable(subs: Run['subs'], selected: Run['subs'], printed: number, max: number) {
  const offset = 3 + subs.length, length = offset + selected.length
  const words = buffer(length)
  words[0] = printed
  words[1] = max
  words[2] = subs.length
  rows(words, 3, subs)
  for (let i = 0; i < selected.length; i++) words[offset + i] = subs.indexOf(selected[i])
  run('available', words, length)
  return !!words[0]
}

export function nativeSelection(quote: BreakQuote, subs: number[], picking: boolean, ordered: boolean) {
  if (subs.length > quote.max) return false
  const native = quote.native, eligible = quote.eligible
  const offset = 9 + eligible.length + (native?.length ?? 0), length = offset + subs.length
  const words = buffer(length)
  words[0] = quote.max
  words[1] = quote.exact ?? -1
  words[2] = quote.per
  words[3] = quote.fixedBatch ? 1 : 0
  words[4] = +picking
  words[5] = +ordered
  words[6] = quote.nativeLimit ?? Infinity
  words[7] = eligible.length
  words[8] = native?.length ?? 0
  for (let i = 0; i < eligible.length; i++) words[9 + i] = eligible[i]
  if (native) for (let i = 0; i < native.length; i++) words[9 + eligible.length + i] = native[i]
  for (let i = 0; i < subs.length; i++) {
    // Do not coerce wire strings, null or booleans into a legal index.
    if (!Number.isSafeInteger(subs[i])) return false
    words[offset + i] = subs[i]
  }
  run('select', words, length)
  return !!words[0]
}

export function nativeCost(quote: BreakQuote, count: number) {
  const words = buffer(6)
  words.set([count, quote.per, quote.boost, quote.price, quote.clicks ?? 0, quote.breakCounter?.count ?? 0])
  run('cost', words, 6)
  return {
    credits: words[0], clicks: words[1],
    ...(count && quote.counterBoost && { counterBoost: quote.counterBoost }),
    ...(count && quote.breakCounter && { breakCounter: { type: quote.breakCounter.type, count: words[2] } }),
  }
}

const steps = ['finish', 'prompt', 'break'] as const
export function nativeRemaining(subs: Run['subs'], printed: number, endOnly: boolean,
  chosen: number, selection: ManualBreak | undefined, automatic: boolean) {
  const length = 6 + subs.length
  const words = buffer(length)
  words.set([printed, +endOnly, chosen, +(selection === 'optional'), +(selection === 'exact'), +automatic])
  rows(words, 6, subs, endOnly)
  run('resolve', words, length)
  const remaining = subs.filter((_, i) => words[6 + i])
  return { remaining, next: steps[words[0]] }
}

const targets = { chosenServer: 1, zero: 2, equal: 3, outermost: 4, innermost: 5, central: 6, strength: 7 }
export function nativeTarget(rule: keyof typeof targets, a: number, b = 0) {
  const words = buffer(3)
  words[0] = targets[rule]
  words[1] = a
  words[2] = b
  run('target', words, 3)
  return !!words[0]
}

type Plan = {
  diff: number; left: number; max: number; money: number; pump: number; pumpCost: number
  breaks: number; breakCost: number; canTarget: boolean
  counterCost?: number; counters?: number; boostStrength?: number; boostBalance?: number
  gripPump?: number; hand: number
}
type Offers = {
  grip?: { cards: number; charges: number }
  quick?: { times: number; spend: number; affordable: number; boostCounters?: number; total?: number }
}

export function planBreak(plan: Plan): Offers {
  const { diff, left, max, money, pump, pumpCost, breaks, breakCost, counterCost, boostStrength, gripPump } = plan
  if (nativeBreakers) {
    const words = buffer(15)
    words[0] = diff
    words[1] = left
    words[2] = max
    words[3] = money
    words[4] = pump
    words[5] = pumpCost
    words[6] = breaks
    words[7] = breakCost
    words[8] = +plan.canTarget
    words[9] = counterCost ?? 0
    words[10] = plan.counters ?? 0
    words[11] = boostStrength ?? 0
    words[12] = plan.boostBalance ?? 0
    words[13] = gripPump ?? 0
    words[14] = plan.hand
    run('plan', words, 15)
    const result: Offers = {}
    if (words[0]) result.grip = { cards: words[0], charges: words[1] }
    if (words[2] >= 0) {
      result.quick = { times: words[2], spend: words[3], affordable: words[4], boostCounters: words[5] || undefined }
      if (words[6] >= 0) result.quick.total = words[6]
    }
    return result
  }
  const charges = counterCost ? Math.floor((plan.counters ?? 0) / counterCost) : Infinity
  const offers: Offers = {}
  if (!charges || !breaks) return offers
  if (gripPump && diff > 0) {
    const cards = Math.ceil(diff / gripPump)
    if (cards <= plan.hand) offers.grip = { cards, charges }
  }
  if (!plan.canTarget) return offers
  const boostCounters = boostStrength && diff > 0 && !pump ? Math.ceil(diff / boostStrength) : undefined
  if (boostCounters && (plan.boostBalance ?? 0) < boostCounters) return offers
  const times = diff <= 0 || boostCounters ? 0 : pump <= 0 ? Infinity : Math.ceil(diff / pump)
  const spend = times * pumpCost
  if (!Number.isFinite(times) || money < spend + breakCost) return offers
  const affordable = Math.min(charges, breakCost ? Math.floor((money - spend) / breakCost) : left)
  const total = spend + Math.ceil(left / breaks) * breakCost
  offers.quick = { times, spend, affordable, boostCounters }
  if (left <= max && left <= affordable * breaks && money >= total) offers.quick.total = total
  return offers
}

type Activation = {
  quotedCount: number; quotedPrice: number; count?: number; price?: number
  counter?: number; taxed?: boolean; pending: number
}

// A saved plan can resume only the selected interface. A price or batch
// change cancels the next activation before the player spends anything.
export function authorizedBatch(activation: Activation) {
  const { quotedCount, quotedPrice, count, price, counter, taxed, pending } = activation
  if (nativeBreakers) {
    const words = buffer(7)
    words.set([quotedCount, quotedPrice, count ?? -1, price ?? -1, counter ?? -1, taxed === undefined ? -1 : +taxed, pending])
    run('activate', words, 7)
    return words[0]
  }
  const batch = Math.min(quotedCount, pending)
  const valid = counter === undefined ? count === quotedCount && price === quotedPrice
    : counter === quotedCount && count !== undefined && count >= batch &&
      (taxed === undefined || (!taxed && price === quotedPrice))
  return valid ? batch : 0
}
