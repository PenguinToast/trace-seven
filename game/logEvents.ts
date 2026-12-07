import type { BoardEvent, Side, View } from './types.ts'
import type { StructuredLog } from './engine/logMessages.ts'
import { legacyLog } from './engine/legacyLog.ts'

// The public log and exported replays store turn dividers as plain lines.
export const turnHeader = (turn: number, side: Side) => `Turn ${turn} · ${side}`
export function parseTurnHeader(line: string) {
  const header = /^Turn (\d+) · (corp|runner)$/i.exec(line)
  if (header) return { turn: Number(header[1]), side: header[2].toLowerCase() as Side }
}

type Window = Pick<View, 'log' | 'logCount' | 'logMessages'>

// Compatibility for rolling windows produced before structured receipts.
export function logWindow(view: Window): StructuredLog[] {
  return view.logMessages ?? view.log.map(legacyLog)
}
export function newLogMessages(previous: Window | undefined, current: Window) {
  const n = newEvents(previous, current).length
  return n ? logWindow(current).slice(-n) : []
}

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

export function collectLog(views: Iterable<Window>, structured: true): StructuredLog[]
export function collectLog(views: Iterable<Window>): string[]
export function collectLog(views: Iterable<Window>, structured = false) {
  const events: (string | StructuredLog)[] = []
  let previous: Window | undefined
  for (const view of views) {
    for (const event of (structured ? newLogMessages : newEvents)(previous, view)) events.push(event)
    previous = view
  }
  return events
}

// Read back from the selected position. Repeats take one row in the log,
// so include the entire run even when it spans several recorded windows.
export function replayLogTail(views: readonly Window[], index: number, rows: number, structured: true): {lines: StructuredLog[]; more: boolean}
export function replayLogTail(views: readonly Window[], index: number, rows: number): {lines: string[]; more: boolean}
export function replayLogTail(views: readonly Window[], index: number, rows: number, structured = false) {
  const lines: (string | StructuredLog)[] = []
  let previous: string | undefined
  for (let i = index; i >= 0; i--) {
    const added = (structured ? newLogMessages : newEvents)(views[i - 1], views[i])
    for (let j = added.length - 1; j >= 0; j--) {
      const line = added[j]
      const raw = typeof line === 'string' ? line : line.raw
      if (raw !== previous && --rows < 0) return { lines: lines.reverse(), more: true }
      previous = raw
      lines.push(line)
    }
  }
  return { lines: lines.reverse(), more: false }
}

// Recover events across a missed frame while they are still in the window.
// An older recording without structured events can still display the log.
export function boardEvents(previous: View, current: View): BoardEvent[] {
  const since = previous.logCount
  if (previous.side !== current.side || since === undefined || !current.events) return []
  const last = previous.events?.at(-1)
  const offset = last?.at === since ? last.offset ?? 0 : 0
  return current.events.filter(e => e.at > since || (e.at === since && (e.offset ?? 0) > offset))
}

export function eventCaption(view: View, event: BoardEvent) {
  if (event.offset) return
  if (view.logCount !== undefined) return view.log[event.at - view.logCount + view.log.length - 1]
}

export function eventMessage(view: View, event: BoardEvent) {
  if (event.offset || view.logCount === undefined) return
  return logWindow(view)[event.at - view.logCount + view.log.length - 1]
}
