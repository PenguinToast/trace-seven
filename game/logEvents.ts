import type { BoardEvent, EventRef, Side, View } from './types.ts'
import type { StructuredLog } from './engine/logMessages.ts'
import { legacyLog } from './engine/legacyLog.ts'
import { boardEvents, eventPosition, eventRef, eventRewind } from './engine/eventWindow.ts'
import { firstNewLine } from './engine/logWindow.ts'
export { boardEvents }

// Current boards carry only the decision's own click, counter and move
// receipts. Older recordings may retain facts from preceding decisions.
export function boardReceipts(before: View, after: View) {
  if (before === after || eventRewind(before, after)) return
  const facts = after.boardReceipts
  if (after.eventCount === undefined) return facts?.filter(r => r.at > (before.logCount ?? 0))
  // Local rule projections can observe the same decision in progress.
  // Each receipt is immutable and the engine only appends until reset.
  const prior = before.boardReceipts
  if (facts && prior?.length && facts[prior.length - 1] === prior.at(-1)) return facts.slice(prior.length)
  return facts
}

// Installs and moves share a public destination. If a copy moves
// twice in one decision only the last arrival can own its final slot.
export function hostMoves(before: View, after: View, events = boardEvents(before, after)) {
  const moves = new Map<string, { host: string; at: number; event?: EventRef; handUid?: string }>()
  for (const e of events)
    if (e.kind === 'install' && e.uid && e.host) moves.set(e.uid, { host: e.host, at: e.at, event: eventRef(after, e) })
  for (const r of boardReceipts(before, after) ?? []) {
    if (r.kind !== 'move' || !r.host) continue
    const last = moves.get(r.uid)
    const position = eventPosition(after, r.event)
    const previous = eventPosition(after, last?.event)
    if (!last || (position && previous ? position >= previous : r.at >= last.at))
      moves.set(r.uid, { host: r.host, at: r.at, event: r.event, handUid: r.fromHand?.uid })
  }
  return moves
}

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
  const n = current.log.length - firstNewLine(previous, current)
  return n ? logWindow(current).slice(-n) : []
}

export function newLogLines(previous: Window | undefined, current: Window): string[] {
  return previous ? current.log.slice(firstNewLine(previous, current)) : current.log
}

export function collectLog(views: Iterable<Window>, structured: true): StructuredLog[]
export function collectLog(views: Iterable<Window>): string[]
export function collectLog(views: Iterable<Window>, structured = false) {
  const events: (string | StructuredLog)[] = []
  let previous: Window | undefined
  for (const view of views) {
    for (const event of (structured ? newLogMessages : newLogLines)(previous, view)) events.push(event)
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
    const added = (structured ? newLogMessages : newLogLines)(views[i - 1], views[i])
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

export function eventCaption(view: View, event: BoardEvent) {
  if (event.offset) return
  if (view.logCount !== undefined) return view.log[event.at - view.logCount + view.log.length - 1]
}

export function eventMessage(view: View, event: BoardEvent) {
  if (event.offset || view.logCount === undefined) return
  return logWindow(view)[event.at - view.logCount + view.log.length - 1]
}
