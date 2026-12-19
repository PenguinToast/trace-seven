import type { View } from '../types.ts'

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
