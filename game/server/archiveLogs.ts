import type { Client } from 'pg'
import type { StructuredLog } from '../engine/logMessages.ts'
import { firstNewLine } from '../engine/logWindow.ts'
import { msg, type Message } from '../engine/messages.ts'
import { playbackBoard } from '../engine/playback.ts'
import { applyBoard, boardDelta } from '../engine/playbackDelta.ts'
import { collectReplayPrintings } from '../engine/replayPrintings.ts'
import type { Viewer } from '../engine/projection.ts'
import { puzzleTurn } from '../puzzles/types.ts'
import type { LogPage } from '../protocol.ts'
import type { Side, View } from '../types.ts'
import { branchCursor, type Reconstruction } from './archiveBranch.ts'
import { logProjection, type ArchiveBase } from './boardStorage.ts'
import { decisionCaption } from './decisionCaptions.ts'
import { checkSeatView, privateBoard, type Match } from './model.ts'
import { afterRevision, type Decision } from './timeline.ts'
import { check } from './validation.ts'

const recentSteps = 64
const pageBytes = 1024 * 1024

type LogStep = {
  rev: number
  end: number
  width: number
  logCount?: number
  caption?: Message
  puzzleTurn?: number
  firstEvent?: StructuredLog
}
type LogBoard = Omit<View, 'actions' | 'log'>
type LogReader = { scan: ReturnType<typeof branchCursor>; side: Viewer }

// The picker often precedes a rewind and a new 64-step log. Timeline
// objects survive only on the common prefix within a recording epoch.
// Retain checked positions across all matches under one shared budget.
const pickerWindow = 96
function pickerPositions() {
  type Position = { side: Side; base: ArchiveBase; board: LogBoard; chars: number }
  const recent = new Map<Decision, Position>()
  const limit = 4 * 1024 * 1024
  let chars = 0
  function remove(d: Decision) {
    chars -= recent.get(d)?.chars ?? 0
    recent.delete(d)
  }
  return {
    get(d: Decision, side: Viewer) {
      const position = recent.get(d)
      return position?.side === side ? position : undefined
    },
    put(d: Decision, position: Position) {
      if (position.chars > limit) return
      remove(d)
      recent.set(d, position)
      chars += position.chars
      while (recent.size > pickerWindow || chars > limit) remove(recent.keys().next().value!)
    },
    clear() { recent.clear(); chars = 0 },
  }
}

type EventLog = {
  read: LogReader
  recordingEpoch?: number
  entries: StructuredLog[]
  steps: LogStep[]
}

type PageCursor = {
  branch: number
  epoch?: number
  read: LogReader
  last: NonNullable<LogPage['previous']>
  tail?: LogPage
}

// Stored and cached positions must go through the same viewer and field restrictions.
function logBoard(raw: LogBoard, side: Viewer) {
  const view: View = { ...raw, actions: [], log: [] }
  const board = playbackBoard(side === 'spectator' || side === 'omni' ? view : privateBoard(view, side))
  delete board.choices
  delete board.decklist
  delete board.corp.deckOrder
  delete board.runner.deckOrder
  return board
}

// Advance the context by just the outgoing deltas. Keep the rest of the
// masked page intact and the checked archive base at the old tip.
function resumePage(first: Decision, cursor?: PageCursor): LogPage {
  if (!cursor?.tail || cursor.last.step < first.rev)
    return { previous: cursor?.last.step === first.parent ? cursor.last : undefined, steps: [] }
  const { steps } = cursor.tail
  let { previous } = cursor.tail
  const skip = steps.findIndex(d => d.step === first.rev)
  check(skip >= 0, 'This recording is incomplete.')
  for (let i = 0; i < skip; i++) {
    const { step, board } = steps[i]
    previous = { step, board: applyBoard(previous?.board, board) }
  }
  return { previous, steps: steps.slice(skip) }
}

export function archiveLogs(db: Client) {
  const picker = pickerPositions()
  // Idle cursors retain their branch tip and checked results. Keep only
  // a few sets of scratch buffers warm as players alternate requests.
  const projections = new Map<LogReader, ReturnType<typeof logProjection>>()
  function logReader(id: string, side: Viewer, base?: ArchiveBase): LogReader {
    return { scan: branchCursor(db, id, base), side }
  }
  function projectFor(read: LogReader) {
    const project = projections.get(read) ?? logProjection(read.side)
    projections.delete(read)
    projections.set(read, project)
    if (projections.size > 4) projections.delete(projections.keys().next().value!)
    return project
  }
  // Read only the requested seat's events along the live branch. The view may
  // be a few revisions behind the server while the AI is taking a turn.
  const logs = new Map<string, EventLog>()
  async function eventLog(m: Match, side: Viewer, line: Decision[], work?: Reconstruction) {
    const key = m.id + '/' + side
    let cached = logs.get(key)
    logs.delete(key)
    if (!cached || cached.recordingEpoch !== m.recordingEpoch)
      cached = { recordingEpoch: m.recordingEpoch, entries: [], steps: [], read: logReader(m.id, side) }

    // Several rewinds can occur between requests. A matching revision
    // identifies the entire shared prefix within this recording epoch.
    const { steps, entries } = cached
    const before = steps.length
    while (steps.length && steps.at(-1)!.rev !== line[steps.length - 1]?.rev) steps.pop()
    if (steps.length !== before)
      cached.read = logReader(m.id, side, steps.length ? picker.get(line[steps.length - 1], side)?.base : undefined)
    const last = steps.at(-1)
    entries.length = last?.end ?? 0
    const player = side === 'corp' || side === 'runner'
    let previous = last && { logCount: last.logCount, log: entries.slice(last.end - last.width).map(e => e.raw) }
    for (let i = steps.length; i < line.length; i += 128) {
      const project = projectFor(cached.read)
      await cached.read.scan(line, i, Math.min(line.length, i + 128), (link, saved, base) => {
        const { rev } = link
        const { board, messages, playback, caption, chars } = project(saved, base)
        if (player) checkSeatView(board, side)
        if (player && steps.length >= line.length - pickerWindow)
          picker.put(link, { side, base, board, chars })
        const current = { log: messages.map(e => e.raw), logCount: board.logCount }
        const added = messages.slice(firstNewLine(previous, current))
        for (const entry of added) entries.push(entry)
        // Only retain the actor's private choices. A mandatory turn draw
        // belongs to the new turn, not the preceding decision.
        steps.push({ rev, end: entries.length, width: messages.length, logCount: board.logCount,
          ...(m.puzzle && player && { puzzleTurn: puzzleTurn(board, side) }),
          caption: player && playback.kind !== 'opening'
            ? playback.actor === side ? decisionCaption(playback, caption) : msg('Decision') : undefined,
          firstEvent: added[0]?.turn === undefined ? added[0] : undefined })
        previous = current
      }, work)
    }
    logs.set(key, cached)
    if (logs.size > 64) logs.delete(logs.keys().next().value!)
    return { entries, steps }
  }

  // Forward pagination has its own cursor so a full read preserves the recent page.
  const readers = new Map<string, PageCursor>()
  async function logPage(m: Match, side: Viewer, path: Decision[], after?: number, work?: Reconstruction): Promise<LogPage> {
    const recent = after === undefined
    const start = recent ? Math.max(0, path.length - recentSteps) : afterRevision(path, after)
    const first = path[start]
    check(first && (recent || first.parent === after), 'This recording is incomplete.')
    const tip = path.at(-1)!.rev
    const key = m.id + '/' + side + (recent ? '/tail' : '/prefix')
    const cached = readers.get(key)
    readers.delete(key)
    // Never seed a lagging client from a future revision or an abandoned branch.
    const cursor = cached && cached.branch === m.branch && cached.epoch === m.recordingEpoch &&
      (recent ? cached.last.step <= tip : cached.last.step === after) ? cached : undefined
    if (cursor?.tail && cursor.last.step === tip) {
      readers.set(key, cursor)
      return cursor.tail
    }

    const page = resumePage(first, cursor)
    let previous = cursor?.last.board
    const end = Math.min(path.length, start + 1024)
    let bytes = 0
    const recordPrints = collectReplayPrintings(m.printings, page)
    if (recordPrints) {
      let board = page.previous?.board
      if (board) bytes += recordPrints(board)
      // Only retain pins visible in the part of the cached tail we send.
      if (cursor?.tail?.printings) for (const entry of page.steps) {
        board = applyBoard(board, entry.board)
        bytes += recordPrints(board)
      }
    }
    function append(step: number, raw: LogBoard, recordedAt?: number) {
      const board = logBoard(raw, side)
      if (recordPrints) bytes += recordPrints(board)
      if (step === first.parent) page.previous = { step, board }
      else {
        const change = boardDelta(previous, board)
        const entry = { step, board: change, recordedAt: Object.keys(change).length ? recordedAt : undefined }
        if (!recent) bytes += Buffer.byteLength(JSON.stringify(entry)) + 1
        page.steps.push(entry)
      }
      previous = board
    }

    // Fill any missing context and suffix from the picker, even when the
    // last page predates the picker. Resume scanning at the latest checked base.
    let next = start + page.steps.length
    if (start && !page.previous) next--
    let base: ArchiveBase | undefined
    while (recent && next < end) {
      const checked = picker.get(path[next], side)
      if (!checked) break
      append(path[next].rev, checked.board, checked.base.state.recordedAt)
      next++
      base = checked.base
    }
    const read = !base && cursor ? cursor.read : logReader(m.id, side, base)
    while (next < end) {
      const stop = Math.min(Math.max(start, next) + recentSteps, end)
      const project = projectFor(read)
      await read.scan(path, next, stop, ({ rev }, saved, base) => append(rev, project(saved, base).board, base.state.recordedAt), work)
      next = stop
      if (bytes >= pageBytes) break
    }
    const step = page.steps.at(-1)!.step
    const tail = recent && Buffer.byteLength(JSON.stringify(page)) <= pageBytes ? page : undefined
    if (tail || step < tip) {
      readers.set(key, { branch: m.branch, epoch: m.recordingEpoch, read, last: { step, board: previous! }, tail })
      if (readers.size > 16) readers.delete(readers.keys().next().value!)
    }
    return page
  }

  return { eventLog, logPage, clear() { projections.clear(); picker.clear(); logs.clear(); readers.clear() } }
}
