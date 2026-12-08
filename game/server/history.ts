import type { Client } from 'pg'
import { promisify } from 'node:util'
import { gzip } from 'node:zlib'
import { english, joinMessages, labeled, msg, type Message } from '../engine/messages.ts'
import { boardDelta, type Board } from '../engine/playbackDelta.ts'
import { readPlaybackMove } from '../engine/playbackMove.ts'
import { packBoard, playbackBoard, playbackWriter } from '../engine/playback.ts'
import { expandArchive, recordingReader, readStored, type ArchiveBase } from './boardStorage.ts'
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

type EventLog = {
  read: ReturnType<typeof recordingReader>
  branch: number
  recordingEpoch?: number
  head: number
  last?: Pick<View, 'log' | 'logCount'>
  entries: StructuredLog[]
  firstEvent: Map<number, StructuredLog>
  moveCaptions: Map<number, Message>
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
export function matchHistory(db: Client) {
  async function frames(m: Match, revisions: number[]) {
    if (!revisions.length) return new Map<number, FrameRow>()
    const { rows } = await db.query<FrameRow>('SELECT rev,frame FROM steps WHERE id=$1 AND rev=ANY($2::int[])', [
      m.id,
      revisions,
    ])
    return new Map(rows.map((step) => [step.rev, step]))
  }
  async function timeline(m: Match) {
    const { rows: all } = await db.query<Decision>(
      `SELECT rev,parent,side,turn,phase FROM steps
       LEFT JOIN decisions USING(id,rev) WHERE id=$1 AND rev<=$2 ORDER BY rev DESC`,
      [m.id, m.head],
    )
    return branchPath(all, m.head)
  }
  // Read only the requested seat's events along the live branch. The view may
  // be a few revisions behind the server while the AI is taking a turn.
  const logs = new Map<string, EventLog>()
  async function eventLog(m: Match, side: Side | 'spectator' | 'omni', revision: number, path?: Decision[]) {
    const key = m.id + '/' + side
    let cached = logs.get(key)
    if (cached?.branch !== m.branch || cached.recordingEpoch !== m.recordingEpoch || cached.head > revision) {
      cached = { branch: m.branch, recordingEpoch: m.recordingEpoch, head: -1, entries: [], firstEvent: new Map(),
        moveCaptions: new Map(), read: recordingReader(db, m.id) }
    }
    logs.delete(key)
    const through = Math.min(revision, m.head)
    if (cached.head < through) {
      const after = cached.head
      // Fetch links for just the unseen suffix of an open log.
      const line = path ?? branchPath((await db.query<Pick<Decision, 'rev' | 'parent'>>(
        'SELECT rev,parent FROM steps WHERE id=$1 AND rev>$2 AND rev<=$3 ORDER BY rev DESC',
        [m.id, after, m.head],
      )).rows, m.head)
      const revisions = line.filter(d => after < d.rev && d.rev <= through).map(d => d.rev)
      for (let i = 0; i < revisions.length; i += 128) {
        const batch = revisions.slice(i, i + 128)
        const rows = await cached.read(batch)
        for (const rev of batch) {
          const record = rows.get(rev)!
          const { frame, playback } = record
          // Reuse the same read for the rewind index. Keep private choices
          // only in the actor's cache, never in the other seat's log.
          if (playback.kind !== 'opening' && (side === 'corp' || side === 'runner'))
            cached.moveCaptions.set(rev, playback.actor === side ? decisionCaption(playback, record.caption) : msg('Decision'))
          const view = side === 'spectator' || side === 'omni' ? frame[side] : seatView(frame, side)
          check(view?.logMessages, 'Public log unavailable')
          const { log, logCount } = view
          const current = { log, logCount }
          const added = view.logMessages.slice(firstNewLine(cached.last, current))
          for (const entry of added) cached.entries.push(entry)
          // Don't attribute the next turn's mandatory draw to the preceding decision.
          if (added.length && added[0].turn === undefined) cached.firstEvent.set(rev, added[0])
          cached.last = current
          cached.head = rev
        }
      }
    }
    logs.set(key, cached)
    if (logs.size > 64) logs.delete(logs.keys().next().value!)
    return cached
  }
  async function matchLog(m: Match, side: Side | 'spectator' | 'omni', revision: number, structured = false) {
    const { entries } = await eventLog(m, side, revision)
    return structured ? entries : entries.map(entry => entry.raw)
  }

  // Load the live ribbon from the tail, then stream the missing prefix
  // forward only when the full log opens. Keep a single parent per reader
  // so a long match needn't be replayed from the opening for every page.
  const readers = new Map<string, {
    branch: number; epoch?: number; read: ReturnType<typeof recordingReader>
    last: NonNullable<LogPage['previous']>
  }>()
  async function logPage(m: Match, side: Side | 'spectator' | 'omni', through: number, after?: number): Promise<LogPage> {
    const path = (await timeline(m)).filter(d => d.rev <= through)
    const start = after === undefined ? Math.max(0, path.length - 64) : path.findIndex(d => d.parent === after)
    check(start >= 0 && start < path.length, 'This recording is incomplete.')
    const key = m.id + '/' + side
    const cached = readers.get(key)
    readers.delete(key)
    const cursor = cached && cached.branch === m.branch && cached.epoch === m.recordingEpoch &&
      cached.last.step === path[start].parent ? cached : undefined
    const read = cursor?.read ?? recordingReader(db, m.id)
    const page: LogPage = { previous: cursor?.last, steps: [] }
    let previous: Board | undefined = cursor?.last.board
    const end = Math.min(path.length, start + 1024)
    let bytes = 0
    for (let i = start; i < end; i += 64) {
      const batch = path.slice(i, Math.min(i + 64, end))
      const steps = batch.map(d => d.rev)
      if (i === start && start && !cursor) steps.unshift(path[start].parent)
      const records = await read(steps)
      for (const step of steps) {
        const { frame } = records.get(step)!
        const view = side === 'spectator' || side === 'omni' ? frame[side] : seatView(frame, side)
        check(view, 'Public log unavailable')
        // Strip menus and plans with the same allowlist as playback. This
        // feed also needs no move, selected choice, deck order or decklist.
        const board = packBoard(view)
        delete board.choices
        delete board.decklist
        delete board.corp.deckOrder
        delete board.runner.deckOrder
        if (step === path[start].parent) page.previous = { step, board }
        else {
          const entry = { step, board: boardDelta(previous, board) }
          bytes += Buffer.byteLength(JSON.stringify(entry)) + 1
          page.steps.push(entry)
        }
        previous = board
      }
      if (bytes >= 1024 * 1024) break
    }
    const step = page.steps.at(-1)!.step
    if (step < path.at(-1)!.rev) {
      readers.set(key, { branch: m.branch, epoch: m.recordingEpoch, read, last: { step, board: previous! } })
      if (readers.size > 16) readers.delete(readers.keys().next().value!)
    }
    return page
  }

  async function history(m: Match, s: Side) {
    const fullPath = await timeline(m)
    const { firstEvent, moveCaptions } = await eventLog(m, s, m.head, fullPath)
    const path = fullPath.slice(1)
    const history: HistoryPoint[] = []
    const read = recordingReader(db, m.id)
    for (let i = 0; i < path.length; i += 128) {
      const batch = path.slice(i, i + 128)
      const parents = await read(batch.filter(d => d.turn == null || d.phase == null).map(d => d.parent))
      for (const d of batch) {
        const caption = moveCaptions.get(d.rev)
        check(caption, 'This recording is incomplete.')
        const entry = scopedPoint(decisionPoint(d, caption, parents.get(d.parent)?.frame), s)
        // Mask the opponent's decision first, then attach only what *this* seat saw.
        if (d.side !== s) {
          entry.eventMessage = firstEvent.get(d.rev)
          entry.event = entry.eventMessage?.raw
        }
        else if (canRewindFree(m, s, entry.rev)) entry.free = true
        history.push(entry)
      }
    }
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
      for (const d of batch) {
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
      for (const d of batch) {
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

  return { frames, timeline, matchLog, logPage, history, replay, recording, playback, playbackRecording }
}
