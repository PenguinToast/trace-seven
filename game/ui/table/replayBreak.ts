import type { Tape } from '../../protocol.ts'
import { runIce } from '../../decisionLabels.ts'
import { rowSlots, rowIds } from '../../engine/breakPlan.ts'
import { cards, printedFace } from '../../catalog.ts'
import { coversEvents, eventCursor, eventRef } from '../../engine/eventWindow.ts'
import { cardPaymentMessage } from '../../engine/gameplayMessages.ts'
import { counter } from '../../engine/logMessages.ts'
import { opaque, cardName, joinMessages, msg, named, type Message } from '../../engine/messages.ts'
import { moveMessage, type PlaybackMove } from '../../engine/playbackMove.ts'
import { boardEvents } from '../../logEvents.ts'
import type { BoardEvent, CardAction, CardPayment, CounterCost, EventRef, ResourceChange, View } from '../../types.ts'
import { boostKey, breakKeys, paymentKey, receiptKey } from '../../engine/recordedLinks.ts'
import { phaseCosts, splitPrice, totalPrice, type BreakPayment } from './breakPayment.ts'
import { runSourceFace } from './runReminder.ts'

type Break = Extract<PlaybackMove, { kind: 'break' }>
type Evidence = Pick<View, 'resources' | 'boardReceipts' | 'statChanges'>
type Paid = { boost?: number; cost: number; counters: CounterCost[]; card?: CardPayment | null }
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

type Debit = { phase: 'boost' | 'break' | 'pending'; credits: number; counter?: CounterCost; clicks: number; cards: number }

// The activation identifies the ability. Its receipts identify the accounts
// it actually spent from, including viruses donated by a different card.
function debits(move: Break, events: readonly BoardEvent[], view: Evidence,
  reference: (e: BoardEvent) => EventRef | undefined, activations: readonly string[] = []): Debit[] | undefined {
  const { breaker, cardPayment, counterBoost, breakCounter } = move
  if (!breaker || !('id' in breaker)) return
  const current = new Map<EventRef, BoardEvent>()
  for (const e of events) {
    const ref = reference(e)
    if (ref !== undefined) {
      if (current.has(ref)) return
      current.set(ref, e)
    }
  }
  // An authorized activation can be charged before it produces a result.
  // Only an explicit request link can establish ownership during this gap.
  const payments = new Map<string, Debit>()
  for (const key of activations) payments.set(key, { phase: 'pending', credits: 0, clicks: 0, cards: 0 })
  const owned = (a?: CardAction) => a && a.uid === breaker.uid && a.id === breaker.id
  for (const e of events) {
    if (e.kind !== 'run' || (!e.boost && !e.break)) continue
    const action = e.action
    if (!action || !owned(action) || reference(e) === undefined || (e.boost && e.break)) return
    const owner = e.boost ? (e.cause?.kind === 'event' ? current.get(e.cause.event) : undefined) : e
    if (!owner || owner.action?.key !== action.key) return
    const prior = payments.get(action.key)
    const phase = e.boost ? 'boost' : 'break'
    if (prior && prior.phase !== 'pending' && prior.phase !== phase) return
    payments.set(action.key, { phase, credits: 0, clicks: 0, cards: 0 })
  }
  // Ignore unrelated changes. Reject a debit if only one of the event
  // and the receipt identifies this invocation.
  function charge(action?: CardAction, event?: EventRef) {
    const owner = event !== undefined ? current.get(event) : undefined
    const payment = owner?.action && payments.get(owner.action.key)
    if (!payment && (!action || !payments.has(action.key))) return
    if (!action || !owned(action) || !owner || owner.action?.key !== action.key) return false
    return payment
  }
  function withdrawal(d: ResourceChange) {
    if (d.owner !== 'payment' || d.cause?.kind !== 'card')
      return charge(d.action, d.cause?.kind === 'event' ? d.cause.event : undefined)
    // An immediate payment can precede its break event. It has no event
    // link yet, but names the paying copy and its exact invocation.
    if (!d.action || !payments.has(d.action.key)) return
    if (!owned(d.action) || d.cause.id !== d.action.id || d.cause.uid !== d.action.uid) return false
    return payments.get(d.action.key)
  }
  for (const d of view.resources ?? []) {
    if (d.side !== 'runner' || d.reason !== 'paid' || d.amount >= 0) continue
    const paid = withdrawal(d)
    if (paid === undefined) continue
    if (!paid || (d.sourceId && d.sourceId !== breaker.id) || (d.sourceUid && d.sourceUid !== breaker.uid)) return
    paid.credits -= d.amount
  }
  for (const d of view.boardReceipts ?? []) {
    if ((d.kind !== 'counter' && d.kind !== 'clicks' && d.kind !== 'clickCost') || d.amount >= 0) continue
    const paid = charge(d.action, d.event)
    if (paid === undefined) continue
    if (!paid) return
    if (d.kind === 'counter') {
      const type = d.counter
      if ((type !== 'power' && type !== 'virus') || (type === 'power' && d.uid !== breaker.uid) ||
          (paid.counter && paid.counter.type !== type)) return
      const matches = (paid.phase !== 'break' && type === counterBoost?.type) ||
        (paid.phase !== 'boost' && type === breakCounter?.type)
      if (!matches) return
      paid.counter = { type, count: (paid.counter?.count ?? 0) - d.amount }
    } else if (d.side === 'runner') {
      if (paid.phase === 'boost') return
      paid.clicks -= d.amount
    }
  }
  for (const e of events) {
    if ((e.kind !== 'trash' && e.kind !== 'effect') || !e.cardPayment || !e.action || !payments.has(e.action.key)) continue
    const paid = charge(e.action, reference(e))
    if (!paid || paid.phase === 'boost' || e.cardPayment.kind !== cardPayment?.kind) return
    if (e.cardPayment.kind === 'trashSelf' && (e.kind !== 'trash' || e.uid !== breaker.uid)) return
    paid.cards += e.cardPayment.kind === 'trashGrip' ? e.cardPayment.count : 1
  }
  return [...payments.values()]
}

function confirmedPayment(move: Break, all?: Debit[]): Paid | undefined {
  if (!all || all.some(d => d.phase === 'pending')) return
  const { cardPayment, counterBoost, breakCounter } = move
  const boosts = all.filter(p => p.phase === 'boost'), breaks = all.filter(p => p.phase === 'break')
  const boost = boosts.reduce((n, p) => n + p.credits, 0)
  const cost = breaks.reduce((n, p) => n + p.credits, 0)
  const cards = cardPayment?.kind === 'trashGrip' ? cardPayment.count : Number(!!cardPayment)
  // Repeated uses of the same quoted activation pay the same rate. A
  // duplicate debit on one cannot stand in for a missing debit on another.
  if (!breaks.length || boost + cost !== (move.credits ?? 0) || (counterBoost && !boosts.length) ||
      boosts.some(p => p.credits * boosts.length !== boost || (p.counter?.count ?? 0) * boosts.length !== (counterBoost?.count ?? 0)) ||
      breaks.some(p => p.credits * breaks.length !== cost || (p.counter?.count ?? 0) * breaks.length !== (breakCounter?.count ?? 0) ||
        p.clicks * breaks.length !== (move.clicks ?? 0) || p.cards * breaks.length !== cards)) return
  return { boost: boosts.length ? boost : undefined, cost, counters: breakCounter ? [breakCounter] : [], card: cardPayment }
}

// Earlier recordings can lack invocation keys and explicit card costs.
// Keep their caption and board comparisons confined to this reader.
function legacyPayment(move: Break, events: readonly BoardEvent[], before: View, after: View): Paid | undefined {
  const { breaker, credits, breakCounter, counterBoost } = move
  if (!breaker || !('id' in breaker) || !breaker.uid) return
  const boosts = new Set<string>(), breaks = new Set<string>()
  let pumps = 0, trashed = false
  for (const e of events) {
    if (e.kind === 'trash' && e.uid === breaker.uid && !breaks.size) trashed = true
    if (e.kind !== 'run') continue
    if (e.boost) {
      const owner = boostKey(e)
      if (owner) boosts.add(owner)
      pumps++
    }
    if (e.break) for (const key of breakKeys(after, e)) breaks.add(key)
  }
  if (!breaks.size) return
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
  const spent: CounterCost[] = []
  for (const d of after.boardReceipts ?? []) {
    if (d.kind === 'counter' && d.uid === breaker.uid && breaks.has(receiptKey(d.event, d.at) ?? '') && d.amount < 0 &&
        (d.counter === 'power' || d.counter === 'virus')) spent.push({ type: d.counter, count: -d.amount })
  }
  if (!boosts.size && !counterBoost) {
    const counters = breakCounter ? [breakCounter] : spent
    let card: CardPayment | undefined
    if (!counters.length && trashed) card = { kind: 'trashSelf' }
    if (breaker.id === 'matryoshka') {
      const up = runSourceFace(before, breaker.uid)?.hosted?.filter(f => f.id === breaker.id && !f.facedown)
      const down = runSourceFace(after, breaker.uid)?.hosted?.filter(f => f.facedown && up?.some(c => c.uid === f.uid))
      if (down?.length === 1) card = { kind: 'flipHostedCopy' }
    }
    if (cost !== (credits ?? 0) || move.clicks ||
        (breakCounter && spent.filter(c => c.type === breakCounter.type).reduce((n, c) => n + c.count, 0) !== breakCounter.count)) return
    return { cost, counters, card }
  }
  if (counterBoost && pumps !== counterBoost.count) return
  if (spent.some(c => c.type !== breakCounter?.type) ||
      (breakCounter && spent.reduce((n, c) => n + c.count, 0) !== breakCounter.count)) return
  return { boost, cost, counters: spent }
}

type Caption = { message: Message; receipt?: BreakCaption }

function requested(move: Break): Caption {
  return { message: msg('Requested · {0}', moveMessage({ ...move, credits: move.credits || undefined })) }
}

// Show only withdrawals witnessed so far. A smaller number of broken rows
// proves neither how many activations were paid for nor what each cost.
function progress(move: Break, rows: number[], paid: Debit[] | undefined, includeRequest: boolean): Caption {
  const messages: Message[] = includeRequest ? [requested(move).message] : []
  if (rows.length) messages.push(msg('Broke {0}', opaque(rowNumbers(rows))))
  if (paid) {
    const costs: Message[] = []
    const credits = paid.reduce((n, p) => n + p.credits, 0)
    const clicks = paid.reduce((n, p) => n + p.clicks, 0)
    const cards = paid.reduce((n, p) => n + p.cards, 0)
    if (credits) costs.push(msg('{0}₡', credits))
    if (clicks) costs.push(named(clicks === 1 ? '{n} click' : '{n} clicks', { n: clicks }))
    for (const type of ['power', 'virus'] as const) {
      const count = paid.reduce((n, p) => p.counter?.type === type ? n + p.counter.count : n, 0)
      if (count) costs.push(counter(count, type))
    }
    if (cards && move.cardPayment) costs.push(cardPaymentMessage(move.cardPayment.kind === 'trashGrip'
      ? { kind: 'trashGrip', count: cards } : move.cardPayment))
    if (costs.length) messages.push(msg('Paid so far · {0}', joinMessages(costs, ' + ')))
  }
  return { message: joinMessages(messages) }
}

// Legacy recordings only establish payment within one decision.
export function replayBreak(move: Break, before: View, after: View): Caption {
  return caption(move, before, after, boardEvents(before, after)) ?? requested(move)
}

function caption(move: Break, before: View, after: View, events: BoardEvent[], linked?: Request, initial = true): Caption | undefined {
  const { breaker, ice, credits, clicks, breakCounter, counterBoost } = move
  if (!breaker || !('id' in breaker) || !('id' in ice) ||
      !breaker.uid || !ice.uid || ice.uid !== before.run?.ice) return
  if (move.cardPayment !== undefined && !linked && !coversEvents(after, eventCursor(before))) return
  const pending = new Set(move.subroutines)
  if (!pending.size || pending.size !== move.subroutines.length) return
  const offered = rowIds(runIce(before, ice.uid)?.subs)
  const changed = (linked ?? after).statChanges?.some(change =>
    change.stat === 'subroutines' && change.uid === ice.uid &&
    move.subroutines.some(index => change.previousRows?.[index] !== index))
  // An index names a row only within a single layout. A moved row can
  // fulfill the request. A new grant in its former slot cannot.
  const resolved: number[] = []
  let substituted = false
  for (const e of events) {
    if (e.kind !== 'run') continue
    if (e.boost && (e.boost.source !== breaker.uid || e.boost.ice !== ice.uid ||
        resolved.length)) return
    if (e.break) {
      if (e.break.source.uid !== breaker.uid || e.break.ice.uid !== ice.uid ||
          e.break.source.id !== breaker.id || e.break.ice.id !== ice.id) return
      const { indices, rowIds: ids } = e.break
      resolved.push(...indices)
      if (ids && ids.length !== indices.length) return
      if (ids && offered) {
        for (const slot of rowSlots(offered, ids))
          if (slot === null || !pending.delete(slot)) substituted = true
      } else if (changed || ids) {
        // Old tapes have no row identity at resolution. Do not try to
        // recover it from the end-of-frame layout or from the log.
        substituted = true
      } else {
        for (const slot of indices) if (!pending.delete(slot)) substituted = true
      }
    }
  }
  const charges = move.cardPayment === undefined ? undefined
    : debits(move, events, linked ?? after, e => linked ? linked.refs.get(e) : eventRef(after, e), linked?.keys)
  if (substituted || pending.size) {
    // Only an explicit owner relates a different selection to this
    // request. A paid activation can also have no surviving targets.
    if (substituted && !linked) return
    const rows = substituted ? resolved : move.subroutines.filter(i => !pending.has(i))
    if (!rows.length && !charges?.some(d => d.credits || d.counter || d.clicks || d.cards)) return
    return progress(move, rows, charges, initial)
  }
  const paid = move.cardPayment === undefined
    ? legacyPayment(move, events, before, after) : confirmedPayment(move, charges)
  if (!paid) return
  const { boost, cost, counters, card } = paid
  const pieces = breaker.uid === ice.uid ? [ice] : [breaker, ice]
  const names = joinMessages(pieces.map(f => cardName(printedFace(cards[f.id], f.face))))
  const indices = opaque(rowNumbers(move.subroutines))
  if (boost === undefined) {
    const parts = [msg('Break {0}', indices)]
    if (cost) parts.push(msg('{0}₡', cost))
    if (clicks) parts.push(named(clicks === 1 ? '{n} click' : '{n} clicks', { n: clicks }))
    let flip: Message | undefined
    if (card?.kind === 'flipHostedCopy') flip = cardPaymentMessage(card)
    else if (card) parts.push(cardPaymentMessage(card))
    const action = joinMessages(parts)
    const message = joinMessages([names, action, ...counters.map(c => counter(c.count, c.type)), ...(flip ? [flip] : [])])
    return { message, receipt: { names, action, counters, flip } }
  }
  if (card || clicks || boost + cost !== credits || !(counterBoost || boost)) return
  const payment = phaseCosts(boost, cost, counterBoost, breakCounter)
  const detail = joinMessages([splitPrice(payment), msg('{0}', indices)], ' ')
  return { message: joinMessages([names, totalPrice(payment), detail]), receipt: { names, indices, payment } }
}

// Index only explicit memberships in this seat's recording. A payment may
// span several decisions, even another activation on the same breaker.
// Never show a future debit while the player is still choosing a holder.
type Request = {
  start: number
  root: string
  keys: string[]
  refs: Map<BoardEvent, EventRef>
  move: Break
  events: BoardEvent[]
  boardReceipts: NonNullable<View['boardReceipts']>
  resources: NonNullable<View['resources']>
  statChanges: NonNullable<View['statChanges']>
  rows: number
}

const byTape = new WeakMap<Tape, Map<number, Caption>>()
export function breakCaptions(tape: Tape) {
  const cached = byTape.get(tape)
  if (cached) return cached
  const captions = new Map<number, Caption>()
  const requests = new Map<string, Request>()
  const owners = new Map<string, Request>()
  const { views, moves } = tape
  for (let i = 1; i < views.length; i++) {
    const before = views[i - 1], view = views[i], move = moves?.[i]
    const links = view.breakActivations
    if (move?.kind === 'break') {
      const root = links?.find(a => a.activation === a.request)?.request
      if (!root || move.cardPayment === undefined) {
        captions.set(i, replayBreak(move, before, view))
      } else {
        captions.set(i, requested(move))
        requests.set(root, { start: i, root, keys: [], refs: new Map(), move, events: [], boardReceipts: [], resources: [], statChanges: [], rows: 0 })
      }
    }
    if (!requests.size) continue
    if (view.side !== before.side || !coversEvents(view, eventCursor(before))) {
      requests.clear()
      owners.clear()
      continue
    }
    for (const { request, activation } of links ?? []) {
      const entry = requests.get(request)
      if (entry && !owners.has(activation)) {
        owners.set(activation, entry)
        entry.keys.push(activation)
      }
    }
    const touched = new Set<Request>()
    for (const e of boardEvents(before, view)) {
      const entry = e.action && owners.get(e.action.key)
      if (!entry) continue
      const ref = eventRef(view, e)
      if (ref !== undefined) entry.refs.set(e, ref)
      entry.events.push(e)
      if ((e.kind === 'trash' || e.kind === 'effect') && e.cardPayment) touched.add(entry)
      if (e.kind === 'run' && (e.boost || e.break)) {
        entry.rows += e.break?.indices.length ?? 0
        touched.add(entry)
      }
    }
    for (const d of view.resources ?? []) {
      const entry = d.action && owners.get(d.action.key)
      if (!entry) continue
      entry.resources.push(d)
      if (d.reason === 'paid' && d.amount < 0) touched.add(entry)
    }
    for (const d of view.boardReceipts ?? []) {
      const entry = d.action && owners.get(d.action.key)
      if (!entry) continue
      entry.boardReceipts.push(d)
      if ((d.kind === 'counter' || d.kind === 'clicks' || d.kind === 'clickCost') && d.amount < 0) touched.add(entry)
    }
    for (const d of view.statChanges ?? []) if (d.stat === 'subroutines')
      for (const entry of requests.values()) if ('uid' in entry.move.ice && entry.move.ice.uid === d.uid) entry.statChanges.push(d)
    // An intervening break can also resume its parent on this frame.
    // Keep both owners' information, in the order of their outcomes.
    const updates: Caption[] = []
    for (const entry of touched) {
      const result = caption(entry.move, views[entry.start - 1], view, entry.events, entry, i === entry.start)
      if (result) updates.push(result)
      else if (i === entry.start) updates.push(requested(entry.move))
      if (entry.rows < entry.move.subroutines.length) continue
      requests.delete(entry.root)
      for (const key of entry.keys) owners.delete(key)
    }
    if (updates.length) {
      if (move?.kind === 'break' && ![...touched].some(e => e.start === i))
        updates.unshift(captions.get(i)!)
      captions.set(i, updates.length === 1 ? updates[0] : { message: joinMessages(updates.map(u => u.message)) })
    }
  }
  byTape.set(tape, captions)
  return captions
}
