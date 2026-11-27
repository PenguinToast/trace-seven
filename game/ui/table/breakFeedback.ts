import { cards } from '../../catalog.ts'
import type { BoardEvent, SubroutineBreak } from '../../types.ts'

// A shortcut resolves one activation at a time. Only combine adjacent
// results from the same two pieces in this frame. Keep intervening events in order.
export function groupBreaks(events: BoardEvent[]) {
  const groups: BoardEvent[] = []
  for (const event of events) {
    const last = groups.at(-1)
    const a = last?.kind === 'run' && last.break
    const b = event.kind === 'run' && event.break
    if (a && b && !a.full && a.ice.uid === b.ice.uid && a.source.uid === b.source.uid &&
        a.live - b.indices.length === b.live && !b.indices.some(i => a.indices.includes(i))) {
      groups[groups.length - 1] = { ...event, break: { ...b, indices: [...a.indices, ...b.indices] } }
    } else groups.push(event)
  }
  return groups
}

export function breakCaption({ source, ice, indices, live, full }: SubroutineBreak, compact = false) {
  const targets = indices.map(i => '#' + (i + 1)).join(', ')
  const result = full ? 'Fully broken' : 'Broke ' + targets + ' · ' + live + ' live'
  if (compact) return full ? result + ' · ' + cards[ice.id].title : result
  const cardsUsed = source.uid === ice.uid ? cards[ice.id].title :
    cards[source.id].title + ' → ' + cards[ice.id].title
  return result + ' · ' + cardsUsed + (full ? ' (' + targets + ')' : '')
}
