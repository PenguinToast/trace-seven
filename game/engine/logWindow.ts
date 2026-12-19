import type { BoardEvent, View } from '../types.ts'

type Window = Pick<View, 'log' | 'logCount'>

// Compare consecutive frames of the same branch and perspective.
export function firstNewLine(previous: Window | undefined, current: Window) {
  if (!previous) return 0
  const { log, logCount } = current
  if (logCount !== undefined && previous.logCount !== undefined) {
    const added = logCount - previous.logCount
    return added > 0 ? Math.max(0, log.length - added) : log.length
  }
  // Legacy tapes only kept a rolling window. Prefer the largest overlap.
  // Completely identical windows are indistinguishable from a silent step.
  const prev = previous.log
  let shared = Math.min(prev.length, log.length)
  while (shared && !log.slice(0, shared).every((entry, i) => entry === prev[prev.length - shared + i]))
    shared--
  return shared
}

// Recover events across a missed frame while they are still in the window.
// An older recording without structured events can still display the log.
export function eventStart(view: Pick<View, 'logCount' | 'log' | 'eventSpan'>) {
  return Math.max(0, (view.logCount ?? 0) - (view.eventSpan ?? view.log.length))
}

export function eventOffset(view: Pick<View, 'events' | 'logCount'>) {
  const last = view.events?.at(-1)
  return last?.at === view.logCount ? last?.offset : undefined
}

export function eventsSince(current: Pick<View, 'events'>, since: number | undefined, offset = 0): BoardEvent[] {
  if (since === undefined || !current.events) return []
  return current.events.filter(e => e.at > since || (e.at === since && (e.offset ?? 0) > offset))
}

export function boardEvents(previous: View, current: View): BoardEvent[] {
  return previous.side === current.side ? eventsSince(current, previous.logCount, eventOffset(previous)) : []
}
