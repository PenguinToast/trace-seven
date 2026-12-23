import type { BoardEvent, CardAction, EventId, EventRef, View } from '../types.ts'
import { sameJSON } from './playbackDelta.ts'

// Each audience sees a contiguous suffix of its own stream. Its length
// and the last ordinal suffice even when adjacent events are identical.
type Window = Pick<View, 'eventCount' | 'events' | 'logCount'> & {
  log?: readonly unknown[]
  logMessages?: readonly unknown[]
}
export type EventCursor = { eventCount?: number; eventId?: EventId; logCount?: number; offset?: number }

// A retained event keeps its ordinal as the viewer's window slides.
export function eventOrdinal(events: readonly BoardEvent[], index: number, count?: number) {
  return count === undefined ? events[index].at : count - events.length + index + 1
}

// Resolve only in this audience's retained events. In particular, a legacy
// ordinal must never match the event now occupying that slot in a new stream.
export function eventByRef(view: Window, ref?: EventRef): BoardEvent | undefined {
  if (ref === undefined || !view.events) return
  if (typeof ref === 'string') return view.events.find(e => e.eventId === ref)
  if (view.eventCount === undefined) return
  const event = view.events[view.events.length - 1 - (view.eventCount - ref)]
  return event?.eventId === undefined ? event : undefined
}

// Existing TypeScript engine callers can use the original spelling.
export const eventByNumber = eventByRef

export function eventNumber(view: Window, event: BoardEvent): number | undefined {
  if (view.eventCount === undefined || !view.events) return
  const index = view.events.indexOf(event)
  if (index >= 0) return eventOrdinal(view.events, index, view.eventCount)
}

export function eventRef(view: Window, event: BoardEvent): EventRef | undefined {
  return event.eventId ?? eventNumber(view, event)
}

// Sorting a display is the only reason to turn a stable link into a position.
export function eventPosition(view: Window, ref?: EventRef): number | undefined {
  if (typeof ref !== 'string') return ref
  const event = eventByRef(view, ref)
  if (event) return eventNumber(view, event)
}

// Captions can be translated or promoted from legacy wording after import.
// Only the facts of the event are immutable across windows.
function facts(e: BoardEvent) {
  if (e.kind === 'psi' || e.kind === 'prevent') {
    const { effect, effectMessage, ...rest } = e
    return rest
  }
  if (e.kind === 'trace') {
    const { consequence, consequenceMessage, ...rest } = e
    return rest
  }
  return e
}

// A file can restore or clip a suffix between decisions. Keep the observed
// facts for validation only, scoped to this branch and audience. They must
// never expand what a clipped board displays.
export function eventStream() {
  const seen = new Map<EventId, { position: number; event: BoardEvent }>()
  const ids = new Map<number, EventId>()
  const clipped = new Map<EventId, { position: number; at: number }>()
  let count: number | undefined
  let logs: number | undefined
  return {
    actions: new Map<string, CardAction>(),
    get: (id: EventId) => seen.get(id),
    get size() { return seen.size },
    // A wider window may recover a missing parent. Its first reference
    // bounds both the parent's event position and its caption.
    clipped(id: EventId, position: number, at: number) {
      if (position < 1) return false
      const prior = clipped.get(id)
      clipped.set(id, prior ? { position: Math.min(position, prior.position), at: Math.min(at, prior.at) } : { position, at })
      return true
    },
    accept(view: Window) {
      const { events, eventCount, logCount } = view
      if (count !== undefined && (eventCount === undefined || eventCount < count)) return false
      if (logs !== undefined && logCount !== undefined && logCount < logs) return false
      count = eventCount
      logs = logCount ?? logs
      if (!events || eventCount === undefined) return true
      for (const [i, e] of events.entries()) {
        const position = eventOrdinal(events, i, eventCount)
        const prior = ids.get(position)
        if (prior !== undefined && prior !== e.eventId) return false
        if (e.eventId === undefined) continue
        const limit = clipped.get(e.eventId)
        if (limit && (position > limit.position || e.at > limit.at)) return false
        const previous = seen.get(e.eventId)
        if (previous && (previous.position !== position || !sameJSON(facts(previous.event), facts(e)))) return false
        ids.set(position, e.eventId)
        seen.set(e.eventId, { position, event: e })
      }
      return true
    },
  }
}

export function eventCursor(view: Window): EventCursor {
  const last = view.events?.at(-1)
  if (view.eventCount !== undefined) return { eventCount: view.eventCount, ...(last?.eventId && { eventId: last.eventId }) }
  const offset = last?.at === view.logCount ? last?.offset : undefined
  return { logCount: view.logCount, ...(offset && { offset }) }
}

// Knowledge of hidden positions requires an exact seat checkpoint.
export function atCursor(view: Window, cursor?: EventCursor): boolean {
  if (view.eventCount !== undefined) return cursor?.eventCount === view.eventCount && cursor.eventId === view.events?.at(-1)?.eventId
  return cursor?.eventCount === undefined && view.logCount !== undefined &&
    cursor?.logCount === view.logCount && (cursor.offset ?? 0) === (eventCursor(view).offset ?? 0)
}

export function eventRewind(previous: EventCursor & Window, current: EventCursor & Window) {
  if (previous.eventCount !== undefined) {
    if (current.eventCount === undefined || current.eventCount < previous.eventCount) return true
    const id = previous.eventId ?? previous.events?.at(-1)?.eventId
    if (id === undefined) return false
    if (current.eventCount === previous.eventCount && current.eventId !== undefined) return current.eventId !== id
    const overlap = current.events?.at(-1 - (current.eventCount - previous.eventCount))
    return !!overlap && overlap.eventId !== id
  }
  if (previous.logCount === undefined || current.logCount === undefined) return false
  if (previous.logCount !== current.logCount) return current.logCount < previous.logCount
  if (current.eventCount !== undefined) return false
  return (current.offset ?? eventCursor(current).offset ?? 0) < (previous.offset ?? eventCursor(previous).offset ?? 0)
}

// Before independent cursors, tapes identified an event by its caption
// and a silent offset. Use that boundary once when resuming an old save.
function legacyAfter(e: BoardEvent, cursor: EventCursor) {
  return e.at > cursor.logCount! || (e.at === cursor.logCount && (e.offset ?? 0) > (cursor.offset ?? 0))
}

export function coversEvents(view: Window, cursor: EventCursor): boolean {
  if (eventRewind(cursor, view)) return false
  const size = view.events?.length ?? 0
  if (cursor.eventCount !== undefined) return view.eventCount! - cursor.eventCount <= size
  if (cursor.logCount === undefined || view.logCount === undefined) return false
  if (view.eventCount !== undefined)
    return size === view.eventCount || (!!size && !legacyAfter(view.events![0], cursor))
  return view.logCount - cursor.logCount <= (view.log?.length || view.logMessages?.length || 0)
}

export function eventsSince(view: Window, cursor: EventCursor): BoardEvent[] {
  if (!view.events || eventRewind(cursor, view)) return []
  if (cursor.eventCount !== undefined) {
    const added = view.eventCount! - cursor.eventCount
    return added ? view.events.slice(-added) : []
  }
  return cursor.logCount === undefined ? [] : view.events.filter(e => legacyAfter(e, cursor))
}

// Compare successive positions on the same branch and perspective.
export function boardEvents(previous: View, current: View): BoardEvent[] {
  return previous.side === current.side ? eventsSince(current, eventCursor(previous)) : []
}
