import type { BoardEvent, View } from '../types.ts'

// Each audience sees a contiguous suffix of its own stream. Its length
// and the last ordinal suffice even when adjacent events are identical.
type Window = Pick<View, 'eventCount' | 'events' | 'logCount'> & {
  log?: readonly unknown[]
  logMessages?: readonly unknown[]
}
export type EventCursor = { eventCount?: number; logCount?: number; offset?: number }

// A retained event keeps its ordinal as the viewer's window slides.
export function eventOrdinal(events: readonly BoardEvent[], index: number, count?: number) {
  return count === undefined ? events[index].at : count - events.length + index + 1
}

// Only a retained event in this branch and audience is addressable.
export function eventByNumber(view: Window, ordinal?: number): BoardEvent | undefined {
  if (ordinal === undefined || view.eventCount === undefined || !view.events) return
  return view.events[view.events.length - 1 - (view.eventCount - ordinal)]
}

export function eventNumber(view: Window, event: BoardEvent): number | undefined {
  if (view.eventCount === undefined || !view.events) return
  const index = view.events.indexOf(event)
  if (index >= 0) return eventOrdinal(view.events, index, view.eventCount)
}

export function eventCursor(view: Window): EventCursor {
  if (view.eventCount !== undefined) return { eventCount: view.eventCount }
  const last = view.events?.at(-1)
  const offset = last?.at === view.logCount ? last?.offset : undefined
  return { logCount: view.logCount, ...(offset && { offset }) }
}

// Knowledge of hidden positions requires an exact seat checkpoint.
export function atCursor(view: Window, cursor?: EventCursor): boolean {
  if (view.eventCount !== undefined) return cursor?.eventCount === view.eventCount
  return cursor?.eventCount === undefined && view.logCount !== undefined &&
    cursor?.logCount === view.logCount && (cursor.offset ?? 0) === (eventCursor(view).offset ?? 0)
}

export function eventRewind(previous: EventCursor, current: EventCursor) {
  if (previous.eventCount !== undefined)
    return current.eventCount === undefined || current.eventCount < previous.eventCount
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
