import { cardReference, requiresCardId } from '../../catalog.ts'
import { namedCard, type Message } from '../../engine/logMessages.ts'
import { eventMessage } from '../../logEvents.ts'
import type { BoardEvent, Side, View } from '../../types.ts'

export type PublicPileBatch = {
  side: Side
  destination: 'aside' | 'discard' | 'removed' | 'reveal'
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

// Both faceup set-aside rules publish typed card references in this
// event's own caption. Never scan nearby messages or parse translated text.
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

// Preserve occurrences, even if a reaction has already installed a copy
// or returned it to a hidden deck by the time this snapshot reaches us.
export function publicPileBatches(events: readonly BoardEvent[], view: View) {
  const groups: PublicPileBatch[] = []
  for (const [index, e] of events.entries()) {
    let destination: PublicPileBatch['destination'], ids: readonly string[] | undefined
    if (e.kind === 'aside' && e.from === 'deck' && view.logMessages) {
      destination = 'aside'
      ids = setAside(eventMessage(view, e)?.message)
    } else if (e.kind === 'trash' && e.side === 'runner' && e.zone === 'deck' && e.id && !e.facedown) {
      destination = e.removed ? 'removed' : 'discard'
      ids = [e.id]
    } else if (e.kind === 'remove' && e.zone === 'deck' && e.id) {
      destination = 'removed'
      ids = [e.id]
    } else if (e.kind === 'reveal' && e.ids && e.ids.length > 1) {
      // The revealer can show the other player's cards.
      destination = 'reveal'
      ids = e.ids
    } else continue
    if (!ids?.length) continue

    const prev = events[index - 1], last = groups.at(-1)
    if (last && last.events.at(-1) === prev && prev.kind === e.kind && e.at <= prev.at + 1 &&
        last.side === e.side && last.destination === destination && destination !== 'reveal' &&
        !(prev.kind === 'trash' && e.kind === 'trash' && (prev.owner !== e.owner || prev.role !== e.role))) {
      last.ids.push(...ids)
      last.events.push(e)
    } else groups.push({ side: e.side, destination, ids: [...ids], events: [e] })
  }
  return groups
}
