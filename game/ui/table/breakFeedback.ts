import { cards } from '../../catalog.ts'
import type { BoardEvent, BreakerBoost, SubroutineBreak } from '../../types.ts'

// A shortcut resolves one activation at a time. Only combine adjacent
// results from the same two pieces in this frame. Keep intervening events in order.
export function groupBreaks(events: BoardEvent[]) {
  const groups: (BoardEvent & { boosts?: BreakerBoost[] })[] = []
  for (const event of events) {
    const last = groups.at(-1)
    if (event.kind === 'run' && event.boost) {
      const next = event.boost
      const prior = last?.kind === 'run' && last.boost
      if (prior && last.boosts && prior.source === next.source && prior.ice === next.ice && prior.to === next.from) {
        last.boosts.push(next)
        groups[groups.length - 1] = { ...event, boosts: last.boosts }
      } else groups.push({ ...event, boosts: [next] })
      continue
    }
    const a = last?.kind === 'run' && last.break
    const b = event.kind === 'run' && event.break
    if (b && last?.kind === 'run' && last.boost?.source === b.source.uid && last.boost.ice === b.ice.uid) {
      groups[groups.length - 1] = { ...event, boosts: last.boosts }
    } else if (a && b && !a.full && a.ice.uid === b.ice.uid && a.source.uid === b.source.uid &&
        a.live - b.indices.length === b.live && !b.indices.some(i => a.indices.includes(i))) {
      groups[groups.length - 1] = { ...last, ...event, break: { ...b, indices: [...a.indices, ...b.indices] } }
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
