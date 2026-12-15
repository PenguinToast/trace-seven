import type { Face, View } from '../../types.ts'

// Only the projected hand can supply a face. Runner-visible handles are
// reassigned on every access, so use the current breach's receipts to order
// the known copies, even after a seek, rotation or hiding the fan.
export function hqOrder(hand: Face[], events: View['events'] = [], focus?: string) {
  const known = hand.filter(f => f.id)
  if (!known.length) return hand
  const recent: Face[] = []
  const active = known.findIndex(f => f.uid === focus)
  if (active > 0) known.unshift(...known.splice(active, 1))
  // Work backwards so the most recently accessed duplicate gets the pulse.
  for (let i = events.length - 1; i >= 0 && known.length; i--) {
    const event = events[i]
    if (event.kind !== 'run') continue
    if (event.start || event.outcome) break
    const access = event.access
    if (access?.from === 'hq') {
      const match = known.findIndex(f => f.id === access.id)
      if (match >= 0) recent.unshift(...known.splice(match, 1))
    }
    if (access?.index === 1) break
  }
  return [...known, ...recent, ...hand.filter(f => !f.id)]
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
