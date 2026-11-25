import type { View } from './types.ts'

type Window = Pick<View, 'log' | 'logCount'>

// Compare consecutive frames of the same branch and perspective.
export function newEvents(previous: Window | undefined, current: Window): string[] {
  if (!previous) return current.log
  const { log, logCount } = current
  if (logCount !== undefined && previous.logCount !== undefined) {
    const added = logCount - previous.logCount
    return added > 0 ? log.slice(-added) : []
  }
  // Legacy tapes only kept a rolling window. Prefer the largest overlap.
  // Completely identical windows are indistinguishable from a silent step.
  const prev = previous.log
  let shared = Math.min(prev.length, log.length)
  while (shared && !log.slice(0, shared).every((entry, i) => entry === prev[prev.length - shared + i]))
    shared--
  return log.slice(shared)
}

export function collectLog(views: Iterable<Window>): string[] {
  const events: string[] = []
  let previous: Window | undefined
  for (const view of views) {
    for (const event of newEvents(previous, view)) events.push(event)
    previous = view
  }
  return events
}
