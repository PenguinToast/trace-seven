import type { Client } from 'pg'
import { promisify } from 'node:util'
import { gzip } from 'node:zlib'
import { english, joinMessages, labeled, msg, type Message } from '../engine/messages.ts'
import { applyBoard, boardDelta, type Board } from '../engine/playbackDelta.ts'
import { basicClickCounter, readPlaybackMove } from '../engine/playbackMove.ts'
import { playbackBoard, playbackWriter } from '../engine/playback.ts'
import { archiveProjection, logProjection, replayProjection, type ArchiveBase } from './boardStorage.ts'
import { branchCursor, visitBranch, type Reconstruction } from './archiveBranch.ts'
import type { GameplayTelemetry } from './gameplayTelemetry.ts'
import { annotateStep, traceStep, tracingActive } from './tracing.ts'
import { decisionCaption } from './decisionCaptions.ts'
import { firstNewLine } from '../engine/logWindow.ts'
import type { StructuredLog } from '../engine/logMessages.ts'
import { canViewReplay, isSkirmish, maxReplayBytes, replayFormatVersion, rival, type LogPage, type PlaybackTape, type CompactTape, type HistoryPoint, type ReplayResponse, type Tape } from '../protocol.ts'
import type { Side, Frame, View } from '../types.ts'
import { brief, canRewindFree, checkSeatView, matchBacks, privateBoard, scopedPoint, seatView, withoutPreparation, type Match } from './model.ts'
import type { Recording } from './recording.ts'
import { afterRevision, timelineReader, type Decision } from './timeline.ts'
import { check, Invalid } from './validation.ts'

// Old URLs counted every entry on the selected branch, including changes
// to timing settings. Resolve only the requested position while projecting.
export type LegacyBookmark = { move: number; step?: number }

const compress = promisify(gzip)

// Compress only the authorized projection. Start a fresh gzip stream per
// request and account for base64 in the JSON envelope.
export async function compressReplay(tape: Tape | CompactTape | PlaybackTape): Promise<ReplayResponse> {
  const raw = JSON.stringify(tape)
  const zipped = await compress(raw, { level: 3 })
  if (Math.ceil(zipped.length / 3) * 4 + 32 >= Buffer.byteLength(raw)) return tape
  return { encoding: 'gzip', data: zipped.toString('base64') }
}

type LogStep = {
  rev: number
  end: number
  width: number
  logCount?: number
  caption?: Message
  firstEvent?: StructuredLog
}
type Viewer = Side | 'spectator' | 'omni'
type LogBoard = Omit<View, 'actions' | 'log'>
function logReader(db: Client, id: string, side: Viewer, base?: ArchiveBase) {
  return { scan: branchCursor(db, id, base), project: logProjection(side) }
}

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
  read: ReturnType<typeof logReader>
  recordingEpoch?: number
  entries: StructuredLog[]
  steps: LogStep[]
}

function recordedDecision({ playback, caption }: Omit<Recording, 'frame'>, side: Side): Message {
  check(playback.kind !== 'opening' && playback.actor === side, 'This recording is incomplete.')
  return decisionCaption(playback, caption)
}

// Converted recordings can predate the turn/phase index. The target is
// always the parent of the selected move.
function decisionPoint({ parent: rev, side, turn, phase }: Decision, caption: Message, view?: Pick<View, 'turn' | 'phase'>) {
  return { rev, side, turn: turn ?? view!.turn, phase: phase ?? view!.phase, ...labeled(caption) }
}

export function historyPoint(d: Decision, before: Frame, after: Recording) {
  return decisionPoint(d, recordedDecision(after, d.side), seatView(before, d.side))
}

// Use the store's connection and transaction snapshot to follow one branch.
// Raw frames and decisions stay on the server. Public readers scope the
// history and replay before returning them to the requesting seat.
export function matchHistory(db: Client, metrics?: Pick<GameplayTelemetry, 'reconstruction'>) {
  function measure() {
    if (metrics || tracingActive()) return { started: performance.now(), steps: 0, cold: false }
  }
  function finish(path: 'history' | 'log' | 'log_page', work: ReturnType<typeof measure>) {
    if (!work) return
    const outcome = work.cold ? 'cold' : work.steps ? 'incremental' : 'cached'
    metrics?.reconstruction(path, outcome, work.steps, performance.now() - work.started)
    if (tracingActive()) annotateStep({ reader: path, outcome, steps: work.steps })
  }
  const { timeline, clear } = timelineReader(db)
  const picker = pickerPositions()
  // Read only the requested seat's events along the live branch. The view may
  // be a few revisions behind the server while the AI is taking a turn.
  const logs = new Map<string, EventLog>()
  async function eventLog(m: Match, side: Side | 'spectator' | 'omni', line: Decision[], work?: Reconstruction) {
    const key = m.id + '/' + side
    let cached = logs.get(key)
    logs.delete(key)
    if (!cached || cached.recordingEpoch !== m.recordingEpoch)
      cached = { recordingEpoch: m.recordingEpoch, entries: [], steps: [], read: logReader(db, m.id, side) }

    // Several rewinds can occur between requests. A matching revision
    // identifies the entire shared prefix within this recording epoch.
    const { steps, entries } = cached
    const before = steps.length
    while (steps.length && steps.at(-1)!.rev !== line[steps.length - 1]?.rev) steps.pop()
    if (steps.length !== before)
      cached.read = logReader(db, m.id, side, steps.length ? picker.get(line[steps.length - 1], side)?.base : undefined)
    const last = steps.at(-1)
    entries.length = last?.end ?? 0
    const player = side === 'corp' || side === 'runner'
    let previous = last && { logCount: last.logCount, log: entries.slice(last.end - last.width).map(e => e.raw) }
    const { scan, project } = cached.read
    for (let i = steps.length; i < line.length; i += 128) {
      await scan(line, i, Math.min(line.length, i + 128), (link, saved, base) => {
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
          caption: player && playback.kind !== 'opening'
            ? playback.actor === side ? decisionCaption(playback, caption) : msg('Decision') : undefined,
          firstEvent: added[0]?.turn === undefined ? added[0] : undefined })
        previous = current
      }, work)
    }
    logs.set(key, cached)
    if (logs.size > 64) logs.delete(logs.keys().next().value!)
    return cached
  }
  async function matchLog(m: Match, side: Side | 'spectator' | 'omni', revision: number, structured = false) {
    const work = measure()
    const { entries } = await eventLog(m, side, await timeline(m, revision), work)
    const result = structured ? entries.slice() : entries.map(entry => entry.raw)
    finish('log', work)
    return result
  }

  // Keep the last 64 masked deltas for the live ribbon. Streaming the
  // earlier log forward has its own cursor so it won't evict the ribbon.
  const readers = new Map<string, {
    branch: number; epoch?: number; read: ReturnType<typeof logReader>
    last: NonNullable<LogPage['previous']>
    tail?: LogPage
  }>()
  async function logPage(m: Match, side: Side | 'spectator' | 'omni', through: number, after?: number): Promise<LogPage> {
    const work = measure()
    const path = await timeline(m, through)
    const start = after === undefined ? Math.max(0, path.length - 64) : afterRevision(path, after)
    check(start < path.length && (after === undefined || path[start].parent === after), 'This recording is incomplete.')
    const key = m.id + '/' + side + (after === undefined ? '/tail' : '/prefix')
    const cached = readers.get(key)
    readers.delete(key)
    // Revisions are immutable on this branch within one recording epoch.
    // Never seed a reader from a future position when the client lags.
    const cursor = cached && cached.branch === m.branch && cached.epoch === m.recordingEpoch &&
      (after === undefined ? cached.last.step <= path.at(-1)!.rev : cached.last.step === after) ? cached : undefined
    if (cursor?.tail && cursor.last.step === path.at(-1)!.rev) {
      readers.set(key, cursor)
      finish('log_page', work)
      return cursor.tail
    }
    const page: LogPage = { previous: cursor?.last.step === path[start].parent ? cursor.last : undefined, steps: [] }
    let previous: Board | undefined = page.previous?.board
    if (cursor?.tail && cursor.last.step >= path[start].rev) {
      const tail = cursor.tail
      const skip = tail.steps.findIndex(d => d.step === path[start].rev)
      check(skip >= 0, 'This recording is incomplete.')
      // Roll the context forward using only the outgoing deltas. Keep the
      // checked archive base at the tip for projecting the new suffix.
      page.previous = tail.previous
      for (const { step, board } of tail.steps.slice(0, skip))
        page.previous = { step, board: applyBoard(page.previous?.board, board) }
      page.steps = tail.steps.slice(skip)
      previous = cursor.last.board
    }
    const end = Math.min(path.length, start + 1024)
    let bytes = 0
    function append(step: number, raw: LogBoard) {
      // Apply the same playback allowlist and seat masking to every source.
      const view: View = { ...raw, actions: [], log: [] }
      const board = playbackBoard(side === 'spectator' || side === 'omni' ? view : privateBoard(view, side))
      delete board.choices
      delete board.decklist
      delete board.corp.deckOrder
      delete board.runner.deckOrder
      if (step === path[start].parent) page.previous = { step, board }
      else {
        const entry = { step, board: boardDelta(previous, board) }
        if (after !== undefined) bytes += Buffer.byteLength(JSON.stringify(entry)) + 1
        page.steps.push(entry)
      }
      previous = board
    }
    let base: ArchiveBase | undefined
    if (!cursor && after === undefined) {
      for (let i = Math.max(0, start - 1); i < end; i++) {
        const checked = picker.get(path[i], side)
        if (!checked) break
        append(path[i].rev, checked.board)
        base = checked.base
      }
    }
    const read = cursor?.read ?? logReader(db, m.id, side, base)
    for (let i = start + page.steps.length; i < end; i += 64) {
      const from = i === start && start && !page.previous ? start - 1 : i
      await read.scan(path, from, Math.min(i + 64, end),
        ({ rev }, saved, base) => append(rev, read.project(saved, base).board), work)
      if (bytes >= 1024 * 1024) break
    }
    const step = page.steps.at(-1)!.step
    const tail = after === undefined && Buffer.byteLength(JSON.stringify(page)) <= 1024 * 1024 ? page : undefined
    if (tail || step < path.at(-1)!.rev) {
      readers.set(key, { branch: m.branch, epoch: m.recordingEpoch, read, last: { step, board: previous! }, tail })
      if (readers.size > 16) readers.delete(readers.keys().next().value!)
    }
    finish('log_page', work)
    return page
  }

  // Pre-index saves may lack turn/phase. Read only the actor's parent
  // perspective for those decisions and retain just the missing facts.
  async function legacyParents(m: Match, path: Decision[], work?: Reconstruction) {
    const missing = path.filter(d => d.rev && (d.turn == null || d.phase == null))
    if (!missing.length) return
    const parents = new Map<number, Pick<View, 'turn' | 'phase'>>()
    const project = { corp: archiveProjection('corp'), runner: archiveProjection('runner') }
    const end = afterRevision(path, missing.at(-1)!.parent)
    const read = branchCursor(db, m.id)
    await read(path, 0, end, ({ rev }, saved, base) => {
      const d = missing[parents.size]
      if (rev !== d.parent) return
      const board = project[d.side](saved, base)
      checkSeatView(board, d.side)
      parents.set(rev, { turn: board.turn, phase: board.phase })
    }, work)
    return parents
  }

  async function history(m: Match, s: Side) {
    const work = measure()
    const fullPath = await timeline(m)
    const { steps } = await eventLog(m, s, fullPath, work)
    const history: HistoryPoint[] = []
    const parents = await legacyParents(m, fullPath, work)
    for (let i = 1; i < fullPath.length; i++) {
      const d = fullPath[i]
      const { caption, firstEvent } = steps[i]
      check(caption, 'This recording is incomplete.')
      const entry = scopedPoint(decisionPoint(d, caption, parents?.get(d.parent)), s)
      // Mask the opponent's decision first, then attach only what *this* seat saw.
      if (d.side !== s) {
        entry.eventMessage = firstEvent
        entry.event = entry.eventMessage?.raw
      }
      else if (canRewindFree(m, s, entry.rev)) entry.free = true
      history.push(entry)
    }
    finish('history', work)
    return { history }
  }
  function authorizeReplay(m: Match, s: Side, perspective: Side | 'omni') {
    check(m.winner, 'Complete the match first')
    check(canViewReplay(brief(m, s), perspective), perspective === 'omni'
      ? 'Both seats must share first' : 'Your opponent hasn’t shared that view.')
  }
  async function replay(m: Match, s: Side, perspective: Side | 'omni') {
    authorizeReplay(m, s, perspective)
    return recording(m, s, perspective, await timeline(m))
  }
  async function playback(m: Match, s: Side, perspective: Side | 'omni', bookmark?: LegacyBookmark, stats = false) {
    authorizeReplay(m, s, perspective)
    const clicks = stats && s === perspective && (m.room || isSkirmish(brief(m, s))) ? basicClickCounter(rival(s)) : undefined
    return playbackRecording(m, s, perspective, await timeline(m), undefined, bookmark, clicks)
  }

  // Project only the authorized perspective of the recorded branch.
  async function playbackRecording(m: Match, s: Side, perspective: Side | 'omni', path: Decision[], reported?: number,
    bookmark?: LegacyBookmark, clicks?: ReturnType<typeof basicClickCounter>) {
    check(path[0]?.rev === 0 && path.at(-1)?.rev === m.head, 'This recording is incomplete.')
    const writer = playbackWriter({ version: m.version, perspective, branch: m.branch, cardBacks: matchBacks(m) },
      () => new Invalid('Replay exceeds 32 MiB. Open the final board or match log instead.'))
    const target = bookmark && path[Math.min(bookmark.move, path.length - 1)]
    const project = archiveProjection(perspective)
    await visitBranch(db, m.id, path, (d, saved, base) => {
      const move = readPlaybackMove(saved.playback)
      check(d.rev === 0 ? move.kind === 'opening'
        : move.kind !== 'opening' && move.actor === d.side, 'This recording is incomplete.')
      // Aggregate the two basic actions before masking every opponent input.
      clicks?.add(move)
      writer.append(move, () => {
        const projected = playbackBoard(project(saved, base) as View)
        if (perspective === 'omni') return { ...projected, side: s }
        const { actions, log, responses, ...board } = privateBoard({ ...projected, actions: [], log: [] }, perspective)
        return board
      }, reported === d.rev)
      if (bookmark && d === target) bookmark.step = writer.tape.steps.length - 1
    })
    if (clicks?.counts) writer.tape.opponentClicks = clicks.counts
    return writer.tape
  }
  // Callers authorize the perspective and choose a single branch before
  // reading frames. This expanded reader serves pre-v3 clients only.
  async function recording(m: Match, s: Side, perspective: Side | 'omni', path: Decision[]) {
    check(path[0]?.rev === 0 && path.at(-1)?.rev === m.head, 'This recording is incomplete.')
    const views: View[] = []
    const decisions: string[] = []
    const decisionMessages: Message[] = []
    const result: Tape = { formatVersion: replayFormatVersion, version: m.version, perspective, branch: m.branch, cardBacks: matchBacks(m), views, decisions, decisionMessages }
    function describe({ side, rev }: Decision, record: Omit<Recording, 'frame'>) {
      if (!rev) return msg('Opening deal')
      if (side !== perspective && perspective !== 'omni') return msg(side === 'corp' ? 'corp decision' : 'runner decision')
      return joinMessages([msg(side), recordedDecision(record, side)])
    }
    // Limit the requested perspective only. Private menu size must not
    // affect the other player's export. Reserve room for the RPC envelope.
    const project = replayProjection(perspective)
    let bytes = 1024 + Buffer.byteLength(JSON.stringify(result))
    await visitBranch(db, m.id, path, (d, saved, base) => {
      const record = project(saved, base)
      const board = perspective === 'omni' ? record.view : privateBoard(record.view, perspective)
      const v = withoutPreparation(board)
      if (perspective === 'omni') v.side = s
      const message = describe(d, record)
      const decision = english(message)
      bytes += Buffer.byteLength(JSON.stringify(v)) + Buffer.byteLength(JSON.stringify(decision)) + Buffer.byteLength(JSON.stringify(message)) + 3
      check(bytes <= maxReplayBytes, 'Replay exceeds 32 MiB. Open the final board or match log instead.')
      views.push(v)
      decisions.push(decision)
      decisionMessages.push(message)
    })
    return result
  }

  function traced<Args extends unknown[], T>(read: (...args: Args) => Promise<T>) {
    return (...args: Args) => traceStep('game.reconstruct', () => read(...args))
  }
  function clearHistory() {
    clear()
    picker.clear()
    logs.clear()
    readers.clear()
  }
  return { timeline, clearHistory, matchLog: traced(matchLog), logPage: traced(logPage), history: traced(history),
    replay, recording, playback, playbackRecording }
}
