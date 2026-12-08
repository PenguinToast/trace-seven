import type { LogPage } from '../../protocol.ts'
import type { StructuredLog } from '../../engine/logMessages.ts'
import { applyBoard, type Board } from '../../engine/playbackDelta.ts'
import { restoreView } from '../../engine/recordedMessages.ts'
import { logWindow, newLogMessages } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import { groupBreakLog } from './breakLog.ts'
import { summarizeChanges, type ChangeStep } from './changeSummary.ts'

// Project an observed move once for both the board and the transcript.
// Omniscient recordings can change which seat is nearest between frames.
export function projectStep(previous: View | undefined, view: View, step: number, mode: ChangeStep['mode'], consecutive = true) {
  if (mode !== 'live' && previous && previous.side !== view.side)
    previous = { ...previous, side: view.side }
  const { rows, targets } = summarizeChanges(previous, view)
  const lines = previous ? newLogMessages(previous, view) : []
  const batch: ChangeStep = {
    step, turn: view.turn, mode, logCount: view.logCount, newLines: lines.length, rows,
    cascades: view.cascades?.filter(c => c.complete),
    breaks: previous && consecutive ? groupBreakLog(previous, view, lines, rows) : [],
  }
  return { batch, previous, targets, lines }
}

// Key by the actual perspective's tape. Keep only projected details and
// release them with the tape. Seeking never consults a later position.
const cache = new WeakMap<readonly View[], Map<number, ChangeStep>>()
export function earlierReplaySteps(views: readonly View[], index: number, count: number) {
  const earlier: ChangeStep[] = []
  const start = (views[index].logCount ?? 0) - count
  let steps = cache.get(views)
  if (!steps) cache.set(views, steps = new Map())
  for (let step = index - 1; step >= 0; step--) {
    const view = views[step]
    // Include silent decisions at the leading edge of the visible window.
    if (view.logCount === undefined || view.logCount < start) break
    let batch = steps.get(step)
    if (!batch) {
      batch = projectStep(views[step - 1], view, step, 'replay').batch
      steps.set(step, batch)
    }
    if (batch.rows.length || batch.cascades?.length || batch.breaks?.length) earlier.push(batch)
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
    const { batch, lines: added } = projectStep(previous, view, entry.step, 'history')
    lines.push(...(previous ? added : logWindow(view)))
    if (batch.rows.length || batch.cascades?.length || batch.breaks?.length) history.push(batch)
    previous = view
  }
  return { lines, history: history.reverse() }
}
