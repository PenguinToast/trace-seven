import type { Client } from 'pg'
import { promisify } from 'node:util'
import { gzip } from 'node:zlib'
import { english, joinMessages, labeled, msg, type Message } from '../engine/messages.ts'
import { applyBoard, boardDelta, type Board } from '../engine/playbackDelta.ts'
import { readPlaybackMove } from '../engine/playbackMove.ts'
import { playbackBoard, playbackWriter } from '../engine/playback.ts'
import { expandArchive, logReader, queryArchive, recordingReader, readStored, type ArchiveBase, type Reconstruction } from './boardStorage.ts'
import { archiveSlice } from './queues.ts'
import type { GameplayTelemetry } from './gameplayTelemetry.ts'
import { annotateStep, traceStep, tracingActive } from './tracing.ts'
import { decisionCaption } from './decisionCaptions.ts'
import { firstNewLine } from '../engine/logWindow.ts'
import type { StructuredLog } from '../engine/logMessages.ts'
import { canViewReplay, maxReplayBytes, replayFormatVersion, type LogPage, type PlaybackTape, type CompactTape, type HistoryPoint, type ReplayResponse, type Tape } from '../protocol.ts'
import type { Side, Frame, View } from '../types.ts'
import { brief, canRewindFree, matchBacks, privateBoard, scopedPoint, seatView, withoutPreparation, type Match } from './model.ts'
import type { FrameRow, Recording, Step } from './recording.ts'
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

type Decision = Omit<Step, 'frame'> & { turn: number; phase: string }
// Rows arrive newest first and can include abandoned lines. Replay indexes
// always count from the opening deal on the specified head's parent path.
export function branchPath<T extends Pick<Step, 'rev' | 'parent'>>(rows: T[], head: number) {
  return rows.filter(step => {
    if (step.rev !== head) return false
    head = step.parent
    return true
  }).reverse()
}

type LogStep = {
  rev: number
  end: number
  width: number
  logCount?: number
  caption?: Message
  firstEvent?: StructuredLog
}
type EventLog = {
  read: ReturnType<typeof logReader>
  branch: number
  recordingEpoch?: number
  entries: StructuredLog[]
  steps: LogStep[]
}

function recordedDecision({ playback, caption }: Recording, side: Side): Message {
  check(playback.kind !== 'opening' && playback.actor === side, 'This recording is incomplete.')
  return decisionCaption(playback, caption)
}

// Converted recordings can predate the turn/phase index. The target is
// always the parent of the selected move.
function decisionPoint({ parent: rev, side, turn, phase }: Decision, caption: Message, before?: Frame) {
  const view = before && seatView(before, side)
  return { rev, side, turn: turn ?? view!.turn, phase: phase ?? view!.phase, ...labeled(caption) }
}

export function historyPoint(d: Decision, before: Frame, after: Recording) {
  return decisionPoint(d, recordedDecision(after, d.side), before)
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
  async function frames(m: Match, revisions: number[]) {
    if (!revisions.length) return new Map<number, FrameRow>()
    const { rows } = await queryArchive<FrameRow>(db, 'SELECT rev,frame FROM steps WHERE id=$1 AND rev=ANY($2::int[])', [
      m.id,
      revisions,
    ])
    return new Map(rows.map((step) => [step.rev, step]))
  }
  async function timeline(m: Match) {
    const { rows: all } = await traceStep('db.timeline', () => db.query<Decision>(
      `SELECT rev,parent,side,turn,phase FROM steps
       LEFT JOIN decisions USING(id,rev) WHERE id=$1 AND rev<=$2 ORDER BY rev DESC`,
      [m.id, m.head],
    ))
    return branchPath(all, m.head)
  }
  // Read only the requested seat's events along the live branch. The view may
  // be a few revisions behind the server while the AI is taking a turn.
  const logs = new Map<string, EventLog>()
  async function eventLog(m: Match, side: Side | 'spectator' | 'omni', revision: number, work?: Reconstruction, path?: Decision[]) {
    const key = m.id + '/' + side
    let cached = logs.get(key)
    logs.delete(key)
    if (!cached || cached.recordingEpoch !== m.recordingEpoch)
      cached = { branch: m.branch, recordingEpoch: m.recordingEpoch, entries: [], steps: [], read: logReader(db, m.id, side) }

    // A caption-only client following the same branch only needs new links.
    const { steps, entries } = cached
    const through = Math.min(revision, m.head)
    const head = steps.at(-1)?.rev ?? -1
    const after = !path && cached.branch === m.branch && head <= through ? head : -1
    let line: Pick<Decision, 'rev' | 'parent'>[] = path ?? []
    if (!path && after !== through) {
      const { rows } = await traceStep('db.timeline', () => db.query<Pick<Decision, 'rev' | 'parent'>>(
        'SELECT rev,parent FROM steps WHERE id=$1 AND rev>$2 AND rev<=$3 ORDER BY rev DESC',
        [m.id, after, m.head],
      ))
      line = branchPath(rows, m.head).filter(d => d.rev <= through)
    }

    // Several rewinds can occur between requests. Revisions are immutable
    // within an epoch, so a matching revision identifies the shared prefix.
    if (after === -1) {
      const before = steps.length
      while (steps.length && steps.at(-1)!.rev !== line[steps.length - 1]?.rev) steps.pop()
      if (steps.length !== before) cached.read = logReader(db, m.id, side)
    }
    cached.branch = m.branch
    const last = steps.at(-1)
    entries.length = last?.end ?? 0
    const player = side === 'corp' || side === 'runner'
    let previous = last && { logCount: last.logCount, log: entries.slice(last.end - last.width).map(e => e.raw) }
    for (let i = after === -1 ? steps.length : 0; i < line.length; i += 128) {
      const batch = line.slice(i, i + 128).map(d => d.rev)
      const rows = await cached.read(batch, work)
      for (const rev of batch) {
        const { board, messages, playback, caption } = rows.get(rev)!
        if (player) check(board.side === side && !board.corp.deckOrder && !board.runner.deckOrder, 'Seat view unavailable')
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
      }
    }
    logs.set(key, cached)
    if (logs.size > 64) logs.delete(logs.keys().next().value!)
    return cached
  }
  async function matchLog(m: Match, side: Side | 'spectator' | 'omni', revision: number, structured = false) {
    const work = measure()
    const { entries } = await eventLog(m, side, revision, work)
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
    const { rows } = await traceStep('db.timeline', () => db.query<Pick<Decision, 'rev' | 'parent'>>(
      'SELECT rev,parent FROM steps WHERE id=$1 AND rev<=$2 ORDER BY rev DESC', [m.id, m.head],
    ))
    const path = branchPath(rows, m.head).filter(d => d.rev <= through)
    const start = after === undefined ? Math.max(0, path.length - 64) : path.findIndex(d => d.parent === after)
    check(start >= 0 && start < path.length, 'This recording is incomplete.')
    const key = m.id + '/' + side + (after === undefined ? '/tail' : '/prefix')
    const cached = readers.get(key)
    readers.delete(key)
    // Revisions are immutable on this branch within one recording epoch.
    // Never seed a reader from a future position when the client lags.
    const cursor = cached && cached.branch === m.branch && cached.epoch === m.recordingEpoch &&
      (after === undefined ? cached.last.step <= path.at(-1)!.rev : cached.last.step === after) ? cached : undefined
    const read = cursor?.read ?? logReader(db, m.id, side)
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
    for (let i = start + page.steps.length; i < end; i += 64) {
      const batch = path.slice(i, Math.min(i + 64, end))
      const steps = batch.map(d => d.rev)
      if (i === start && start && !page.previous) steps.unshift(path[start].parent)
      const records = await read(steps, work)
      const pause = archiveSlice()
      for (const step of steps) {
        await pause()
        // The stored board is already compact. Keep the playback allowlist
        // and seat-specific masking without expanding and repacking captions.
        const raw = records.get(step)!.board
        const view = { ...raw, actions: [], log: [] } as View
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

  async function history(m: Match, s: Side) {
    const work = measure()
    const fullPath = await timeline(m)
    const { steps } = await eventLog(m, s, m.head, work, fullPath)
    const history: HistoryPoint[] = []
    const read = recordingReader(db, m.id)
    for (let i = 1; i < fullPath.length; i += 128) {
      const batch = fullPath.slice(i, i + 128)
      const parents = await read(batch.filter(d => d.turn == null || d.phase == null).map(d => d.parent), work)
      for (const [j, d] of batch.entries()) {
        const { caption, firstEvent } = steps[i + j]
        check(caption, 'This recording is incomplete.')
        const entry = scopedPoint(decisionPoint(d, caption, parents.get(d.parent)?.frame), s)
        // Mask the opponent's decision first, then attach only what *this* seat saw.
        if (d.side !== s) {
          entry.eventMessage = firstEvent
          entry.event = entry.eventMessage?.raw
        }
        else if (canRewindFree(m, s, entry.rev)) entry.free = true
        history.push(entry)
      }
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
  async function playback(m: Match, s: Side, perspective: Side | 'omni', bookmark?: LegacyBookmark) {
    authorizeReplay(m, s, perspective)
    return playbackRecording(m, s, perspective, await timeline(m), undefined, bookmark)
  }

  // Project only the authorized perspective of the recorded branch.
  async function playbackRecording(m: Match, s: Side, perspective: Side | 'omni', path: Decision[], reported?: number, bookmark?: LegacyBookmark) {
    check(path[0]?.rev === 0 && path.at(-1)?.rev === m.head, 'This recording is incomplete.')
    const writer = playbackWriter({ version: m.version, perspective, branch: m.branch, cardBacks: matchBacks(m) },
      () => new Invalid('Replay exceeds 32 MiB. Open the final board or match log instead.'))
    const target = bookmark && path[Math.min(bookmark.move, path.length - 1)]
    let base: ArchiveBase | undefined
    for (let i = 0; i < path.length; i += 64) {
      const batch = path.slice(i, i + 64)
      const rows = await frames(m, batch.map(d => d.rev))
      const pause = archiveSlice()
      for (const d of batch) {
        await pause()
        const step = rows.get(d.rev)
        check(step?.frame.length, 'This position was removed when the match was rewound.')
        const saved = readStored(step.frame)
        check(d.rev === 0 ? d.parent === -1 : saved.base === d.parent, 'This recording is incomplete.')
        base = expandArchive(saved, d.rev, base)
        const move = readPlaybackMove(saved.playback)
        check(d.rev === 0 ? move.kind === 'opening'
          : move.kind !== 'opening' && move.actor === d.side, 'This recording is incomplete.')
        writer.append(move, () => {
          const raw = base!.boards[perspective]
          check(raw, 'This recording lacks that perspective')
          const projected = playbackBoard(raw as View)
          if (perspective === 'omni') return { ...projected, side: s }
          const { actions, log, responses, ...board } = privateBoard({ ...projected, actions: [], log: [] }, perspective)
          return board
        }, reported === d.rev)
        if (bookmark && d === target) bookmark.step = writer.tape.steps.length - 1
      }
    }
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
    function describe({ side, rev }: Decision, record: Recording) {
      if (!rev) return msg('Opening deal')
      if (side !== perspective && perspective !== 'omni') return msg(side === 'corp' ? 'corp decision' : 'runner decision')
      return joinMessages([msg(side), recordedDecision(record, side)])
    }
    // Limit the requested perspective only. Private menu size must not
    // affect the other player's export. Reserve room for the RPC envelope.
    const read = recordingReader(db, m.id)
    let bytes = 1024 + Buffer.byteLength(JSON.stringify(result))
    for (let i = 0; i < path.length; i += 64) {
      const batch = path.slice(i, i + 64)
      const tape = await read(batch.map((d) => d.rev))
      const pause = archiveSlice()
      for (const d of batch) {
        await pause()
        const record = tape.get(d.rev)!
        const { frame } = record
        const board = perspective === 'omni' ? frame.omni : seatView(frame, perspective)
        check(board, 'This recording lacks that perspective')
        const v = withoutPreparation(board)
        if (perspective === 'omni') v.side = s
        const message = describe(d, record)
        const decision = english(message)
        bytes += Buffer.byteLength(JSON.stringify(v)) + Buffer.byteLength(JSON.stringify(decision)) + Buffer.byteLength(JSON.stringify(message)) + 3
        check(bytes <= maxReplayBytes, 'Replay exceeds 32 MiB. Open the final board or match log instead.')
        views.push(v)
        decisions.push(decision)
        decisionMessages.push(message)
      }
    }
    return result
  }

  function traced<Args extends unknown[], T>(read: (...args: Args) => Promise<T>) {
    return (...args: Args) => traceStep('game.reconstruct', () => read(...args))
  }
  function clearHistory() {
    logs.clear()
    readers.clear()
  }
  return { frames, timeline, clearHistory, matchLog: traced(matchLog), logPage: traced(logPage), history: traced(history),
    replay, recording, playback, playbackRecording }
}
