import { rival, type LogPage } from '../../protocol.ts'
import type { StructuredLog } from '../../engine/logMessages.ts'
import { applyBoard, type Board } from '../../engine/playbackDelta.ts'
import { restoreView } from '../../engine/recordedMessages.ts'
import { eventByRef } from '../../engine/eventWindow.ts'
import { logWindow, newLogMessages } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import { breakCaptions, groupBreakLog } from './breakLog.ts'
import { hasLogMetadata, summarizeChanges, type ChangeStep } from './changeSummary.ts'
import { clickCaptions } from './logReceipts.ts'
import type { IncomingLog } from './recapEntries.ts'

// Caption positions are local to the viewer. A silent receipt has no
// caption position of its own, so use its decision instead.
export function logTimes(history: ChangeStep[], first: number, end: number) {
  const captions = new Map<number, number>(), steps = new Map<number, number>()
  for (const { step, recordedAt, logCount, newLines } of history) {
    if (recordedAt === undefined) continue
    steps.set(step, recordedAt)
    if (logCount === undefined) continue
    const start = step ? logCount - (newLines ?? 0) : 0
    for (let i = Math.max(start, first); i < Math.min(logCount, end); i++) captions.set(i, recordedAt)
  }
  return { captions, steps }
}

// Project an observed move once for both the board and the transcript.
// Omniscient recordings can change which seat is nearest between frames.
export function projectStep(previous: View | undefined, view: View, step: number, mode: ChangeStep['mode'], consecutive = true, recordedAt?: number) {
  if (mode !== 'live' && previous && previous.side !== view.side)
    previous = { ...previous, side: view.side }
  const { rows, targets, clickCosts } = summarizeChanges(previous, view, consecutive)
  const lines = previous ? newLogMessages(previous, view) : []
  const batch: ChangeStep = {
    step, turn: view.turn, mode, logCount: view.logCount, newLines: lines.length, rows, clickCosts,
    // At join or after a gap, fetch history before dating the older lines.
    ...((!step || previous && consecutive) && recordedAt !== undefined && { recordedAt }),
    prices: view.boardReceipts?.filter(r => r.kind === 'price'),
    activationClicks: view.boardReceipts?.flatMap(r => {
      if (r.kind !== 'clicks' || r.amount >= 0 || r.action?.kind !== 'ability') return []
      const e = eventByRef(view, r.event)
      // A combined activation already owns a payment event. Only keep a
      // standalone click if its own public invocation survived projection.
      return e?.kind === 'effect' && e.type === 'board' && e.at === r.at &&
        e.action?.key === r.action.key ? [r] : []
    }),
    cascades: view.cascades?.filter(c => c.complete),
    breaks: previous && consecutive ? groupBreakLog(previous, view, lines, rows) : [],
  }
  const incoming = mode === 'live' && previous && view.phase !== 'mulligan'
    ? opponentPreview(previous, view, batch, lines, consecutive) : undefined
  return { batch, previous, targets, lines, incoming }
}

// An empty preview lights the unread indicator without showing a partial
// price or a stale result. The full log recovers skipped moves from history.
function opponentPreview(previous: View, view: View, batch: ChangeStep, lines: StructuredLog[], consecutive: boolean): IncomingLog[] | undefined {
  if (!consecutive) {
    const clipped = (view.logCount ?? 0) - (previous.logCount ?? 0) > lines.length
    return clipped || lines.some(l => l.turn === undefined && l.side !== view.side) ? [] : undefined
  }
  // On compact boards the recap sits over the seats. Leave an opponent's
  // new identity face readable, including with motion disabled. The dot and
  // full transcript still report the move.
  const opponent = rival(view.side)
  const before = previous[opponent].identity, after = view[opponent].identity
  if (before.uid === after.uid && (before.id !== after.id || (before.face ?? 0) !== (after.face ?? 0))) return []
  if (!lines.length) return
  const captions = batch.breaks?.length ? breakCaptions(batch.breaks) : undefined
  const priced = batch.clickCosts?.length ? clickCaptions([batch]) : undefined
  const preview: IncomingLog[] = []
  // Keep the viewer's original ordinal. A filtered caption or a grouped
  // break must not shift a later payment onto the wrong action.
  for (const [i, line] of lines.entries()) {
    const at = (view.logCount ?? 0) - lines.length + i + 1
    const group = captions?.get(at)
    if (group && group.last !== at) continue
    const entry = group?.caption ?? line
    if (entry.turn === undefined && (entry.side ?? previous.decision) !== view.side)
      preview.push({ ...(priced ? priced(entry, at) : entry), at })
  }
  return preview.length ? preview : undefined
}

// Inspectable draw faces depend on the displayed seat. Key by that seat
// within the authorized tape, including after an omniscient viewer flips.
const cache = new WeakMap<readonly View[], Partial<Record<View['side'], Map<number, ChangeStep>>>>()
export function earlierReplaySteps(views: readonly View[], index: number, count: number, near = views[index].side,
  times?: readonly (number | null)[]) {
  const earlier: ChangeStep[] = []
  const start = (views[index].logCount ?? 0) - count
  let seats = cache.get(views)
  if (!seats) cache.set(views, seats = {})
  const steps = seats[near] ??= new Map<number, ChangeStep>()
  for (let step = index - 1; step >= 0; step--) {
    const view = views[step]
    // Include silent decisions at the leading edge of the visible window.
    if (view.logCount === undefined || view.logCount < start) break
    let batch = steps.get(step)
    if (!batch) {
      const shown = view.side === near ? view : { ...view, side: near }
      batch = projectStep(views[step - 1], shown, step, 'replay').batch
      steps.set(step, batch)
    }
    const recordedAt = times?.[step]
    if (recordedAt != null) batch = { ...batch, recordedAt }
    if (hasLogMetadata(batch)) earlier.push(batch)
  }
  return earlier
}

// Decode one page at a time. Keep only the caption and detail projections.
// The preceding board gives the first draw, transfer or break its context.
export function projectLogPage(page: LogPage, near?: View['side']) {
  const lines: StructuredLog[] = [], history: ChangeStep[] = []
  let board = page.previous?.board
  const restore = (raw: Board) => {
    const view = restoreView({ ...structuredClone(raw), actions: [] })
    // A full-information viewer can flip the table independently of
    // the recorded acting seat. Only the displayed orientation changes.
    if (near) view.side = near
    return view
  }
  let previous = board && restore(board)
  for (const entry of page.steps) {
    board = applyBoard(board, entry.board)
    const view = restore(board)
    const { batch, lines: added } = projectStep(previous, view, entry.step, 'history', true, entry.recordedAt)
    lines.push(...(previous ? added : logWindow(view)))
    if (hasLogMetadata(batch)) history.push(batch)
    previous = view
  }
  return { lines, history: history.reverse() }
}
