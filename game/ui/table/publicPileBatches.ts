import { cardReference, requiresCardId } from '../../catalog.ts'
import { namedCard, type Message } from '../../engine/logMessages.ts'
import { receiptKey } from '../../engine/recordedLinks.ts'
import { eventMessage } from '../../logEvents.ts'
import type { BoardEvent, CardCause, Side, View } from '../../types.ts'

export type PublicPileBatch = {
  side: Side
  destination: 'aside' | 'discard' | 'removed' | 'reveal'
  source?: Extract<CardCause, { kind: 'card' }>
  fromAside?: boolean
  ids: string[]
  events: BoardEvent[]
}

type Part = Message | string | number | undefined
const message = (p: Part) => typeof p === 'object' ? p : undefined
function printing(p: Part) {
  const m = message(p)
  if (m?.key !== '@card' || typeof m.args?.[0] !== 'string') return
  if (m.args.id !== undefined) return cardReference(m)?.id
  if (!requiresCardId(m.args[0])) return namedCard(m.args[0])?.id
}

// Earlier recordings identify the faceup cards only in the event's
// caption. Never scan nearby messages or infer cards from deck order.
function setAside(m: Message | undefined) {
  let list: Message | undefined
  if (m?.key === 'Set aside {card}') list = message(m.args?.card)
  else if (m?.key === '@join' && message(m.args?.[0])?.key === 'Set aside faceup' &&
      m.args?.separator === ' · ' && Object.keys(m.args).length === 3)
    list = message(m.args[1])
  if (!list) return
  if (list.key !== '@join') {
    const id = printing(list)
    return id ? [id] : undefined
  }
  if (list.args?.separator !== ', ') return
  const ids: string[] = []
  const count = Object.keys(list.args).length - 1
  for (let i = 0; i < count; i++) {
    const id = printing(list.args[i])
    if (!id) return
    ids.push(id)
  }
  return ids
}

const trashLink = (e: Extract<BoardEvent, { kind: 'trash' }>) =>
  receiptKey(e.cause?.kind === 'event' ? e.cause.event : undefined, e.owner)

function parentEvent(e: BoardEvent) {
  return e.cause?.kind === 'event' ? e.cause.event : e.cause?.kind === 'card' ? e.cause.playEvent : undefined
}

function sameBatch(view: View, a: BoardEvent, b: BoardEvent) {
  if (a.action?.key !== b.action?.key) return false
  const parent = parentEvent(a)
  if (parent !== undefined || parentEvent(b) !== undefined) return parent === parentEvent(b)
  if (a.action) return true
  // Earlier recordings lack invocation IDs. Only those recordings
  // can use consecutive captions as a presentation fallback.
  return a.eventId === undefined && b.eventId === undefined && (view.eventCount !== undefined || b.at <= a.at + 1)
}

// Preserve occurrences, even if a reaction has already installed a copy
// or returned it to a hidden deck by the time this snapshot reaches us.
export function publicPileBatches(events: readonly BoardEvent[], view: View) {
  const groups: PublicPileBatch[] = []
  for (const [index, e] of events.entries()) {
    let destination: PublicPileBatch['destination'], ids: readonly string[] | undefined
    if (e.kind === 'aside' && e.from === 'deck') {
      destination = 'aside'
      ids = e.ids ?? (view.logMessages && setAside(eventMessage(view, e)?.message))
    } else if (e.kind === 'trash' && e.side === 'runner' && e.zone === 'deck' && e.id && !e.facedown) {
      destination = e.removed ? 'removed' : 'discard'
      ids = [e.id]
    } else if (e.kind === 'remove' && (e.zone === 'deck' || e.zone === 'aside') && e.id) {
      destination = 'removed'
      ids = [e.id]
    } else if (e.kind === 'reveal' && e.ids && e.ids.length > 1) {
      // The revealer can show the other player's cards.
      destination = 'reveal'
      ids = e.ids
    } else continue
    if (!ids?.length) continue

    // The public action survives pauses, private notes and nested reactions.
    // Older events may have only an immediate source in their own caption.
    const cause = e.action ? { kind: 'card' as const, id: e.action.id, uid: e.action.uid }
      : e.cause ?? (e.eventId === undefined && view.logMessages ? eventMessage(view, e)?.cause : undefined)
    const source: PublicPileBatch['source'] = cause?.kind === 'card' ? cause
      : !cause && e.kind === 'reveal' && e.source ? { kind: 'card', id: e.source } : undefined
    const fromAside = e.kind === 'remove' && e.zone === 'aside'
    const prev = events[index - 1], last = groups.at(-1)
    if (last && last.events.at(-1) === prev && prev.kind === e.kind &&
        sameBatch(view, prev, e) &&
        last.side === e.side && last.destination === destination && destination !== 'reveal' &&
        last.fromAside === fromAside && last.source?.id === source?.id &&
        last.source?.uid === source?.uid && last.source?.face === source?.face &&
        !(prev.kind === 'trash' && e.kind === 'trash' && (trashLink(prev) !== trashLink(e) || prev.role !== e.role))) {
      last.ids.push(...ids)
      last.events.push(e)
    } else groups.push({ side: e.side, destination, source, fromAside, ids: [...ids], events: [e] })
  }
  return groups
}
