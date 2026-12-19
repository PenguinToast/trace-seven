/** Offline, per-seat knowledge of the Runner's next draws. */
import { cards } from '../../catalog.ts'
import { atCursor, coversEvents, eventCursor, eventsSince, type EventCursor } from '../../engine/eventWindow.ts'
import type { BoardEvent, Side, View } from '../../types.ts'

export type StackMemory = { side: Side; cursor: EventCursor; size: number; top: string[] }

// A public reveal from the stack can also be the result of a search.
// Only these effects explicitly reveal an ordered prefix and leave it in
// place until a separate transfer, install or shuffle.
const reveals = new Set(['prognostic_q_loop', 'hyoubu_institute_absolute_clarity', 'loot_box'])

export function observeStack(v: View, previous?: StackMemory): StackMemory {
  if (v.corp.deckOrder || v.runner.deckOrder || !v.decklist) throw Error('Expected a seat projection')
  const cursor = eventCursor(v)
  const next: StackMemory = { side: v.side, cursor, size: v.runner.deck, top: [] }
  if ((cursor.eventCount ?? cursor.logCount) === undefined) return next
  if (previous && (previous.side !== v.side || !previous.cursor || !coversEvents(v, previous.cursor))) return next
  let size = previous?.size, top = previous?.top ?? []
  function forget() {
    top = []
    size = undefined
  }
  function look(ids: readonly string[]) {
    top = ids.every((id, i) => !top[i] || top[i] === id) ? [...ids, ...top.slice(ids.length)] : [...ids]
  }
  function event(e: BoardEvent) {
    if (e.kind === 'look' && e.side === v.side && e.deck === 'runner') return look(e.ids.slice(0, 8))
    if (e.kind === 'reveal' && e.from === 'deck' && e.ids?.length && reveals.has(e.source ?? '') &&
        e.ids.every(id => cards[id]?.side === 'runner')) {
      look(e.ids)
      return
    }
    if (!('side' in e) || e.side !== 'runner') return
    if (e.kind === 'draw') {
      top = top.slice(e.count)
      if (size !== undefined) size -= e.count
    } else if (e.kind === 'mulligan' || e.kind === 'shuffle' || e.kind === 'order' || e.kind === 'aside' ||
        (e.kind === 'return' && e.destination === 'deck') ||
        (e.kind === 'transfer' && (e.from === 'deck' || e.destination === 'deck')) ||
        ((e.kind === 'install' || e.kind === 'trash' || e.kind === 'remove' || e.kind === 'play') &&
          (!e.zone || e.zone === 'deck'))) forget()
  }
  // Silent movements can follow the last line even if logCount hasn't
  // changed. Always advance the cursor, including when knowledge expires.
  for (const e of previous ? eventsSince(v, previous.cursor) : v.events ?? []) event(e)
  if ((size === undefined || size === next.size) && top.length <= next.size) next.top = top
  return next
}

export function stackMatches(v: View, stack: StackMemory) {
  return stack.side === v.side && stack.size === v.runner.deck && atCursor(v, stack.cursor)
}

// A hypothetical game begins with a separate transcript. Keep the root
// seat's disclosures only. Never replay the synthetic setup over them.
export function rebaseStack(v: View, prior: StackMemory): StackMemory {
  const next = observeStack(v)
  if (prior.side !== v.side || prior.size !== next.size || (v.eventCount ?? v.logCount) === undefined) throw Error('Incompatible stack')
  return { ...next, top: prior.top.slice() }
}
