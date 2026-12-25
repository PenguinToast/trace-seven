import { dealSeed, shuffler } from '../../heist/deal.ts'
import { eventOrdinal } from '../../engine/eventWindow.ts'
import type { Face, View } from '../../types.ts'

// Only the projected hand can supply a face. Runner-visible handles are
// reassigned on every access, so use the current breach's receipts to order
// the known copies, even after a seek, rotation or hiding the fan.
export function hqOrder(hand: Face[], events: View['events'] = [], focus: string | undefined, match: string,
  capacity: number, eventCount?: number, indices?: Map<string, number>) {
  const known = hand.filter(f => f.id)
  if (!known.length) return hand
  const recent: (Face | undefined)[] = []
  const departed: string[] = []
  let first = 0
  const active = known.findIndex(f => f.uid === focus)
  if (active > 0) known.unshift(...known.splice(active, 1))
  // Work backwards so the most recently accessed duplicate gets the pulse.
  for (let i = events.length - 1; i >= 0; i--) {
    const event = events[i]
    if ((event.kind === 'steal' || event.kind === 'addToScore') && event.from === 'hq' ||
        event.kind === 'trash' && event.zone === 'hand' && event.side === 'corp' && event.id)
      departed.push(event.id!)
    if (event.kind !== 'run') continue
    if (event.start || event.outcome) break
    const access = event.access
    if (access?.from === 'hq') {
      first = eventOrdinal(events, i, eventCount)
      const gone = departed.indexOf(access.id)
      const copy = known.findIndex(f => f.id === access.id)
      if (gone >= 0) {
        departed.splice(gone, 1)
        recent.unshift(undefined)
      } else if (copy >= 0) {
        const [face] = known.splice(copy, 1)
        indices?.set(face.uid, access.index)
        recent.unshift(face)
      }
    }
    if (access?.index === 1) break
  }
  // Shuffle the presentation once per breach, independently of the Corp's
  // order and game RNG. Fill visible slots before +N. Remove departed
  // cards *after* shuffling so the next access can't move earlier reveals.
  const order = [...known, ...recent, ...hand.filter(f => !f.id)]
  const shown = order.length > capacity ? capacity - 1 : order.length
  const shuffle = shuffler(dealSeed(match + '/hq/' + first))
  return [...shuffle(order.slice(0, shown)), ...order.slice(shown)].filter((f): f is Face => !!f)
}

// When a steal or trash also advances to the next access, take the
// departing face out first. The next reveal then starts on a sleeve,
// even for consecutive copies of the same title.
export function hqOrigins(before: Face[], next: Face[], focus?: string) {
  const slots = before.map((_, i) => i)
  const gone = before.length - next.length
  if (gone > 0) {
    const active = before.findIndex(f => f.id && f.uid === focus)
    if (active >= 0) slots.splice(active, 1)
    slots.length = next.length
  }
  return slots
}
