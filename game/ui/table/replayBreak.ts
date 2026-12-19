import { cards, printedFace } from '../../catalog.ts'
import { counter } from '../../engine/logMessages.ts'
import { opaque, cardName, joinMessages, msg, named, type Message } from '../../engine/messages.ts'
import { moveMessage, type PlaybackMove } from '../../engine/playbackMove.ts'
import { boardEvents } from '../../logEvents.ts'
import type { CounterCost, View } from '../../types.ts'
import { boostKey, breakKeys, paymentKey, receiptKey } from '../../engine/recordedLinks.ts'
import { splitPrice, totalPrice, type BreakPayment } from './breakPayment.ts'
import { runSourceFace } from './runReminder.ts'

type Break = Extract<PlaybackMove, { kind: 'break' }>
export type BreakCaption = { names: Message; indices: string; payment: BreakPayment } |
  { names: Message; action: Message; counters: CounterCost[]; flip?: Message }

function rowNumbers(rows: number[]) {
  const ranges = []
  for (let i = 0; i < rows.length; i++) {
    const first = rows[i] + 1
    while (rows[i + 1] === rows[i] + 1) i++
    const last = rows[i] + 1
    ranges.push(first === last ? first : first + '–' + last)
  }
  return '#' + ranges.join(',')
}

// The stored move is a quote. It names counter costs but combines all
// credits. Split it only when this decision resolved the quoted rows
// and the debits belong to the boost and break events for these pieces.
export function replayBreak(move: Break, before: View, after: View):
  { message: Message; receipt?: BreakCaption } {
  const { breaker, ice, credits, clicks, breakCounter, counterBoost } = move
  const fallback = () => ({ message: moveMessage({ ...move, credits: credits || undefined }) })
  if (!breaker || !('id' in breaker) || !('id' in ice) ||
      !breaker.uid || !ice.uid || ice.uid !== before.run?.ice) return fallback()
  const events = boardEvents(before, after)
  const boosts = new Set<string>(), breaks = new Set<string>()
  const pending = new Set(move.subroutines)
  if (!pending.size || pending.size !== move.subroutines.length) return fallback()
  let pumps = 0, trashed = false
  for (const e of events) {
    if (e.kind === 'trash' && e.uid === breaker.uid && !breaks.size) trashed = true
    if (e.kind !== 'run') continue
    if (e.boost) {
      if (e.boost.source !== breaker.uid || e.boost.ice !== ice.uid || breaks.size) return fallback()
      const owner = boostKey(e)
      if (owner) boosts.add(owner)
      pumps++
    }
    if (e.break) {
      if (e.break.source.uid !== breaker.uid || e.break.ice.uid !== ice.uid ||
          e.break.source.id !== breaker.id || e.break.ice.id !== ice.id) return fallback()
      for (const i of e.break.indices) if (!pending.delete(i)) return fallback()
      for (const key of breakKeys(after, e)) breaks.add(key)
    }
  }
  if (pending.size || !breaks.size) return fallback()

  let boost = 0, cost = 0
  for (const d of after.resources ?? []) {
    if (d.side !== 'runner' || d.reason !== 'paid' || d.amount >= 0 || d.sourceId !== breaker.id ||
        (d.sourceUid && d.sourceUid !== breaker.uid)) continue
    if (d.cause?.kind !== 'event' && (typeof d.owner !== 'number' || d.owner <= (before.logCount ?? 0))) continue
    const owner = paymentKey(d)
    if (!owner) continue
    if (breaks.has(owner)) cost -= d.amount
    else if (boosts.has(owner)) boost -= d.amount
  }
  const pieces = breaker.uid === ice.uid ? [ice] : [breaker, ice]
  const names = joinMessages(pieces.map(f => cardName(printedFace(cards[f.id], f.face))))
  const indices = opaque(rowNumbers(move.subroutines))
  const spent: CounterCost[] = []
  for (const d of after.boardReceipts ?? []) {
    if (d.kind === 'counter' && d.uid === breaker.uid && breaks.has(receiptKey(d.event, d.at) ?? '') && d.amount < 0 &&
        (d.counter === 'power' || d.counter === 'virus')) spent.push({ type: d.counter, count: -d.amount })
  }
  if (!boosts.size && !counterBoost) {
    // Older selected-row quotes omit additional costs such as trashing
    // Boomerang or spending a power counter with Lobisomem.
    const price = credits || cost
    const parts = [msg('Break {0}', indices)]
    if (price) parts.push(msg('{0}₡', price))
    if (clicks) parts.push(named(clicks === 1 ? '{n} click' : '{n} clicks', { n: clicks }))
    const counters = breakCounter ? [breakCounter] : spent
    if (!counters.length && trashed)
      parts.push(msg('Trash'))
    let flip: Message | undefined
    if (breaker.id === 'matryoshka') {
      const up = runSourceFace(before, breaker.uid)?.hosted?.filter(f => f.id === breaker.id && !f.facedown)
      const down = runSourceFace(after, breaker.uid)?.hosted?.filter(f => f.facedown && up?.some(c => c.uid === f.uid))
      if (down?.length === 1) flip = msg('flip one copy')
    }
    const action = joinMessages(parts)
    const message = joinMessages([names, action, ...counters.map(c => counter(c.count, c.type)), ...(flip ? [flip] : [])])
    return { message, receipt: { names, action, counters, flip } }
  }
  if (clicks || boost + cost !== credits || !(counterBoost || boost)) return fallback()
  if (counterBoost && (boost || pumps !== counterBoost.count)) return fallback()
  if (spent.some(c => c.type !== breakCounter?.type) ||
      (breakCounter && (cost || spent.reduce((n, c) => n + c.count, 0) !== breakCounter.count))) return fallback()
  const payment = { boost: counterBoost ?? boost, breaks: breakCounter ?? cost }
  const detail = joinMessages([splitPrice(payment), msg('{0}', indices)], ' ')
  return { message: joinMessages([names, totalPrice(payment), detail]), receipt: { names, indices, payment } }
}
