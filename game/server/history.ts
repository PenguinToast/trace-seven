import type { Client } from 'pg'
import { promisify } from 'node:util'
import { gzip } from 'node:zlib'
import { english, joinMessages, labeled, msg, type Message } from '../engine/messages.ts'
import type { Viewer } from '../engine/projection.ts'
import { basicClickCounter } from '../engine/playbackMove.ts'
import { archivePlaybackWriter } from '../engine/playback.ts'
import { collectReplayPrintings } from '../engine/replayPrintings.ts'
import { archiveProjection, replayProjection } from './boardStorage.ts'
import { branchCursor, visitBranch, type Reconstruction } from './archiveBranch.ts'
import type { GameplayTelemetry, ReconstructionReader } from './gameplayTelemetry.ts'
import { annotateStep, traceStep, tracingActive } from './tracing.ts'
import { decisionCaption } from './decisionCaptions.ts'
import { archiveLogs } from './archiveLogs.ts'
import { canViewReplay, maxReplayBytes, replayFormatVersion, rival, type PlaybackTape, type CompactTape, type HistoryPoint, type ReplayResponse, type Tape } from '../protocol.ts'
import type { Side, Frame, View } from '../types.ts'
import { brief, deckFormats, canRewindFree, checkSeatView, matchCosmetics, privateBoard, scopedPoint, seatView, withoutPlans, type Match } from './model.ts'
import type { Recording } from './recording.ts'
import { afterRevision, timelineReader, type Decision } from './timeline.ts'
import { check, Invalid } from './validation.ts'
import { UnsupportedArchive, visitPlayback } from './nativeArchive.ts'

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
  const { timeline, clear } = timelineReader(db)
  const logs = archiveLogs(db)

  function reconstruct<T>(reader: ReconstructionReader, m: Match, through: number,
    read: (path: Decision[], work?: Reconstruction) => Promise<T>) {
    return traceStep('game.reconstruct', async () => {
      const traced = tracingActive()
      const work = metrics || traced ? { started: performance.now(), steps: 0, cold: false } : undefined
      if (traced) annotateStep({ reader })
      const result = await read(await timeline(m, through), work)
      if (work) {
        const outcome = work.cold ? 'cold' : work.steps ? 'incremental' : 'cached'
        metrics?.reconstruction(reader, outcome, work.steps, performance.now() - work.started)
        if (traced) annotateStep({ outcome, steps: work.steps })
      }
      return result
    })
  }
  function matchLog(m: Match, side: Viewer, revision: number, structured = false) {
    return reconstruct('log', m, revision, async (path, work) => {
      const { entries } = await logs.eventLog(m, side, path, work)
      return structured ? entries.slice() : entries.map(entry => entry.raw)
    })
  }
  function logPage(m: Match, side: Viewer, through: number, after?: number) {
    return reconstruct('log_page', m, through, (path, work) => logs.logPage(m, side, path, after, work))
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

  function history(m: Match, s: Side) {
    return reconstruct('history', m, m.head, async (path, work) => {
      const { steps } = await logs.eventLog(m, s, path, work)
      const history: HistoryPoint[] = []
      const parents = await legacyParents(m, path, work)
      for (let i = 1; i < path.length; i++) {
        const d = path[i]
        const { caption, firstEvent } = steps[i]
        check(caption, 'This recording is incomplete.')
        const entry = scopedPoint(decisionPoint(d, caption, parents?.get(d.parent)), s)
        // Show the solver's turn even when the decision is a response.
        entry.turn = steps[i - 1].puzzleTurn ?? entry.turn
        // Mask the opponent's decision first, then attach only what *this* seat saw.
        if (d.side !== s) {
          entry.eventMessage = firstEvent
          entry.event = entry.eventMessage?.raw
        }
        else if (canRewindFree(m, s, entry.rev)) entry.free = true
        history.push(entry)
      }
      return { history }
    })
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
    return playbackRecording(m, s, perspective, await timeline(m), undefined, bookmark, stats)
  }

  // Project only the authorized perspective of the recorded branch.
  async function playbackRecording(m: Match, s: Side, perspective: Side | 'omni', path: Decision[], reported?: number,
    bookmark?: LegacyBookmark, stats = false, native = true): Promise<PlaybackTape> {
    const clicks = stats && s === perspective ? basicClickCounter(rival(s)) : undefined
    check(path[0]?.rev === 0 && path.at(-1)?.rev === m.head, 'This recording is incomplete.')
    const writer = archivePlaybackWriter({ deckFormats: deckFormats(m), printings: m.printings,
      version: m.version, perspective, branch: m.branch, ...matchCosmetics(m) },
      () => new Invalid('Replay exceeds 32 MiB. Open the final board or match log instead.'))
    const target = bookmark && path[Math.min(bookmark.move, path.length - 1)]
    try {
      await visitPlayback(db, m.id, path, perspective, (d, move, readBoard, at) => {
        check(d.rev === 0 ? move.kind === 'opening'
          : move.kind !== 'opening' && move.actor === d.side, 'This recording is incomplete.')
        // Aggregate the two basic actions before masking every opponent input.
        clicks?.add(move)
        writer.append(move, () => {
          const projected = writer.project(readBoard() as View)
          if (perspective === 'omni') return { ...projected, side: s }
          const { actions, log, responses, ...board } = privateBoard({ ...projected, actions: [], log: [] }, perspective)
          return board
        }, reported === d.rev, at)
        if (bookmark && d === target) bookmark.step = writer.tape.steps.length - 1
      }, native)
    } catch (error) {
      // Rebuild the writer, counters and bookmark from the same transaction.
      if (native && error instanceof UnsupportedArchive)
        return playbackRecording(m, s, perspective, path, reported, bookmark, stats, false)
      throw error
    }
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
    const result: Tape = { formatVersion: replayFormatVersion, deckFormats: deckFormats(m),
      version: m.version, perspective, branch: m.branch, ...matchCosmetics(m), views, decisions, decisionMessages }
    const recordPrints = collectReplayPrintings(m.printings, result)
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
      const v = withoutPlans(board)
      if (perspective === 'omni') v.side = s
      const message = describe(d, record)
      const decision = english(message)
      bytes += Buffer.byteLength(JSON.stringify(v)) + Buffer.byteLength(JSON.stringify(decision)) + Buffer.byteLength(JSON.stringify(message)) + 3
      if (recordPrints) bytes += recordPrints(v)
      check(bytes <= maxReplayBytes, 'Replay exceeds 32 MiB. Open the final board or match log instead.')
      views.push(v)
      decisions.push(decision)
      decisionMessages.push(message)
    })
    return result
  }

  function clearHistory() {
    clear()
    logs.clear()
  }
  return { timeline, clearHistory, matchLog, logPage, history, replay, recording, playback, playbackRecording }
}
