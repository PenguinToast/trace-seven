import { createHash } from 'node:crypto'
import { isDeepStrictEqual } from 'node:util'
import { choose, type Memory } from '../ai.ts'
import { moveMessage, playedMove, resolvedMove, type PlaybackMove } from '../engine/playbackMove.ts'
import type { PriorityIntent } from '../engine/api.ts'
import { wasCommitted } from '../engine/earlyChoice.ts'
import { english, joinMessages, msg, type Message } from '../engine/messages.ts'
import { decisionMessage } from '../decisionLabels.ts'
import { Match } from '../engine.ts'
import { currentCardPool } from '../engine/poolVersion.ts'
import { replayFormatVersion, type Tape } from '../protocol.ts'
import { authorLines, hasRecording } from '../puzzles/author.ts'
import { currentSolutionVersion, type PublishedPuzzle } from '../puzzles/types.ts'
import { puzzleDecks, puzzleSeed } from '../puzzles/setup.ts'
import type { View } from '../types.ts'
import { version } from '../version.ts'
import { offerFingerprint } from './boardStorage.ts'
import { check } from './validation.ts'
import { boardMoves } from '../boardMoves.ts'
import { privateBoard, withoutPlans } from './model.ts'
import { puzzleChoice, puzzleLine, puzzlePlan, puzzleReply, replayPuzzleMove } from '../puzzles/moves.ts'

// An edited demonstration must invalidate the old tape. Bound the cache
// independently of the size of the catalog, and never cache player attempts.
const demonstrations = new Map<string, Tape>()

// Most recordings need only a new timing version. Replay both ways, requiring
// the same choices (including card copies and opponent plays) and final board
// on every branch. Passes can fall on either side of a privately queued answer.
// Only cache the verdict. Never store private editions or their moves here.
const compatible = new Map<string, boolean>()

function auditLine(p: PublishedPuzzle, line: number, draft: boolean) {
  const audit: Audit = { choices: [], draft, offers: [] }
  const game = replayLine(p, line, audit)
  const result = game.project('omni')
  // Keep the open menu, including a partial payment or a queued answer.
  return { choices: audit.choices, offers: audit.offers, result, intent: game.winner ? undefined : game.priorityIntent }
}

export function migrateSolution(p: PublishedPuzzle, draft = false): PublishedPuzzle {
  // An unrecorded draft can start on today's pool. A single opponent
  // reply on any line is enough to depend on the original menu.
  if (!hasRecording(p) && !p.alternatives?.some(hasRecording)) {
    if (!draft || (p.solutionVersion === currentSolutionVersion && p.solutionPool !== undefined)) return p
    return { ...p, solutionVersion: currentSolutionVersion, solutionPool: p.solutionPool ?? currentCardPool }
  }
  if (p.solutionVersion === currentSolutionVersion) return p
  const updated = { ...p, solutionVersion: currentSolutionVersion } as const
  const key = createHash('sha256').update(JSON.stringify([p, draft])).digest('hex')
  let valid = compatible.get(key)
  if (valid === undefined) {
    valid = true
    try {
      for (let i = 0; i <= (p.alternatives?.length ?? 0); i++) {
        if (!isDeepStrictEqual(auditLine(p, i, draft), auditLine(updated, i, draft))) {
          valid = false
          break
        }
      }
    } catch {
      // Stale or incompatible recordings keep their original timing.
      valid = false
    }
    if (compatible.size >= 256) compatible.delete(compatible.keys().next().value!)
    compatible.set(key, valid)
  }
  return valid ? updated : p
}

// Older seeds spent hosted credits or selected Arissana's sole free program
// automatically. Substitute the current line only for an exact seed match.
export async function catalogSolution(p: PublishedPuzzle) {
  const automaticPayment = !p.solutionVersion && (p.id === 'service-entrance' || p.id === 'leapfrog') && !p.moves.some(m => m.kind === 'pay')
  const automaticProgram = p.id === 'leapfrog' && (p.solutionVersion ?? 1) < 6
  if (automaticPayment || automaticProgram) {
    const { findPuzzle } = await import('../puzzles/index.ts')
    const seed = findPuzzle(p.id)!
    const moves = seed.moves.filter(m => !(automaticPayment && m.kind === 'pay') &&
      !(automaticProgram && m.kind === 'install' && 'id' in m.card && m.card.id === 'flux_capacitor'))
    if (isDeepStrictEqual({ ...p, solutionVersion: seed.solutionVersion }, { ...seed, moves })) return seed
  }
  return migrateSolution(p)
}

type Step = { move: PlaybackMove; message: Message }
type Recording = {
  views: View[]
  steps: Step[]
  pending: { intent: PriorityIntent; index: number; step: Step }[]
  edition?: string
}
type Audit = { choices: PlaybackMove[]; draft: boolean; offers: string[] }

export function verifyPuzzleLine(p: PublishedPuzzle, line: number, edition?: string) {
  if (puzzleLine(p, line).defense) replayLine(p, line)
  else puzzleSolution(p, line, edition)
}

export function puzzleSolution(p: PublishedPuzzle, line = 0, edition?: string): Tape {
  // A solver who encountered a defense should still see a winning example.
  if (puzzleLine(p, line).defense) {
    line = authorLines(p).findIndex(l => !l.defense)
    check(line >= 0, 'This puzzle has no demonstration.')
  }
  // Community editions use the draft ID only for the seed. Keep their tapes
  // out of the shared cache and bound the size of any one demonstration.
  const key = edition ? '' : JSON.stringify([line, p])
  const saved = demonstrations.get(key)
  if (saved) return saved
  const recording: Recording = {
    views: [], steps: [{ move: { kind: 'opening' }, message: msg('Starting position') }], pending: [], edition,
  }
  replayLine(p, line, recording)
  // Only a completed solution can show how to answer before priority closes.
  // Canceled answers stay redacted as passes, just like live match replays.
  const { views, steps, pending } = recording
  for (const { intent, index, step } of pending) if (wasCommitted(intent)) steps[index] = step
  const moves = steps.map(s => s.move)
  const decisionMessages = steps.map(s => s.message)
  const tape: Tape = { formatVersion: replayFormatVersion, version, perspective: p.side, branch: 0, views, moves, decisions: decisionMessages.map(english), decisionMessages }
  if (edition) return tape
  if (demonstrations.size >= 24) demonstrations.delete(demonstrations.keys().next().value!)
  demonstrations.set(key, tape)
  return tape
}

function replayLine(p: PublishedPuzzle, line: number, output?: Recording | Audit) {
  const tape = output && 'steps' in output ? output : undefined
  const audit = output && 'choices' in output ? output : undefined
  const id = line ? p.id + ' · line ' + (line + 1) : p.id
  const { moves, replies, decisions, defense } = puzzleLine(p, line)
  if (defense && !audit?.draft)
    check(replies?.length || decisions?.some(rule => rule.move), 'Record at least one opponent reply.')
  const { corp, runner } = puzzleDecks(p)
  const game = new Match(puzzleSeed(p), corp, runner, undefined, { ...p, id: tape?.edition ?? p.id, replay: true })
  if (game.winner) throw Error(id + ' starts with the game already over')
  const plan = puzzlePlan(p, line)
  const memory: Memory = game.publicQuestions ? {} : { legacyPriority: true }
  let frames = 0, bytes = 0
  function frame() {
    const view = withoutPlans(privateBoard(game.project(p.side, false), p.side))
    frames++
    if (!tape || tape.edition) {
      bytes += Buffer.byteLength(JSON.stringify(view))
      check(bytes <= 16 * 1024 * 1024, 'This puzzle is too large. Shorten the solution, notes or card lists.')
    }
    tape?.views.push(view)
    return view
  }
  let view = frame()
  let index = 0
  while (!game.winner) {
    const side = game.actingSeat
    if (side === p.side) {
      if (audit?.draft && index === moves.length) return game
      if (defense && index === moves.length) break
      const step = replayPuzzleMove(game, moves[index++])
      const { action, record, plan } = puzzleChoice(view, step, id + ' · step ' + index, key => game.playbackMode(side, key))
      audit?.choices.push(record)
      const result = game.apply(side, action.key, plan)
      if (tape) {
        const answer = { move: record, message: joinMessages([msg(side),
          plan ? moveMessage(record) : decisionMessage(view, action)]) }
        if (result === 'deferred') {
          const intent = game.priorityIntent
          if (intent?.side === side && intent.state === 'queued') tape.pending.push({ intent, index: tape.steps.length, step: answer })
          const move = resolvedMove(record, result)
          tape.steps.push({ move, message: joinMessages([msg(side), moveMessage(move)]) })
        } else tape.steps.push(answer)
      }
    } else {
      if (game.publicQuestions) delete memory.legacyPriority
      const v = game.project(side)
      // The author may be paused at any opponent prompt after the last
      // solver move. Even a changed offer the bot passes must survive.
      if (audit?.draft && index === moves.length)
        audit.offers.push(offerFingerprint(v, game.menu()))
      const reply = puzzleReply(v, plan, memory, () => game.project('omni'), id)
      const key = reply?.key ?? choose(v, 'hard', memory, undefined, false)
      if (reply?.resumeTiming) game.resumeTiming(reply.resumeTiming)
      for (const step of boardMoves(game, key, reply?.plan)) {
        if (frames > moves.length + 100) throw Error('Opponent stalled in ' + id)
        tape?.steps.push({ move: { kind: 'private', actor: side }, message: msg(side === 'corp' ? 'corp decision' : 'runner decision') })
        if (audit) {
          const record = step.key === key && reply?.record ||
            playedMove(step.key === key ? v : game.project(side), step.key, step.plan, side, game.playbackMode(side, step.key))
          if (record.kind !== 'pass') audit.choices.push(record)
        }
        game.apply(side, step.key, step.plan)
        view = frame()
      }
      continue
    }
    view = frame()
  }
  if (defense) check(game.winner !== p.side, 'This line wins. Use it as a solution.')
  if ((!defense && game.winner !== p.side) || index !== moves.length) throw Error('Invalid solution for ' + id)
  if ((memory.puzzle?.next ?? 0) !== (decisions?.length ?? replies?.length ?? 0)) throw Error('Unplayed reply in ' + id)
  return game
}
