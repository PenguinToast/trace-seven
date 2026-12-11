import { createHash } from 'node:crypto'
import { isDeepStrictEqual } from 'node:util'
import { choose, type Memory } from '../ai.ts'
import { moveMessage, playedMove, resolvedMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { english, joinMessages, msg } from '../engine/messages.ts'
import { decisionMessage } from '../decisionLabels.ts'
import { Match } from '../engine.ts'
import { replayFormatVersion, type Tape } from '../protocol.ts'
import { currentSolutionVersion, type PublishedPuzzle } from '../puzzles/types.ts'
import { puzzleDecks, puzzleSeed } from '../puzzles/setup.ts'
import { version } from '../version.ts'
import { check } from './validation.ts'
import { privateBoard, withoutPlans } from './model.ts'
import { puzzleChoice, puzzleLine, puzzlePlan, puzzleReply } from './puzzleMoves.ts'

// An edited demonstration must invalidate the old tape. Bound the cache
// independently of the size of the catalog, and never cache player attempts.
const demonstrations = new Map<string, Tape>()

// Most recordings need only a new timing version. Replay both ways, requiring
// the same choices (including card copies and opponent plays) and winning board
// on every branch. Passes can fall on either side of a privately queued answer.
// Only cache the verdict. Never store private editions or their moves here.
const compatible = new Map<string, boolean>()
type Audit = {
  draft: boolean
  choices: PlaybackMove[]
  result?: ReturnType<Match['project']>
  cursor?: ReturnType<Match['project']>
}

export function migrateSolution(p: PublishedPuzzle, draft = false): PublishedPuzzle {
  if (p.solutionVersion === currentSolutionVersion || !p.moves.length) return p
  const updated = { ...p, solutionVersion: currentSolutionVersion } as const
  const key = createHash('sha256').update(JSON.stringify([p, draft])).digest('hex')
  let valid = compatible.get(key)
  if (valid === undefined) {
    valid = true
    try {
      for (let i = 0; i <= (p.alternatives?.length ?? 0); i++) {
        const trace = (puzzle: PublishedPuzzle) => {
          const audit: Audit = { draft, choices: [] }
          demonstrate(puzzle, i, p.id, audit)
          return audit
        }
        if (!isDeepStrictEqual(trace(p), trace(updated))) {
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

// Two original database seeds spent hosted credits automatically. Supply
// their recorded payments only when reading those exact positions and
// lines. New submissions still have to specify every decision.
export async function catalogSolution(p: PublishedPuzzle) {
  if (!p.solutionVersion && (p.id === 'service-entrance' || p.id === 'leapfrog') && !p.moves.some(m => m.kind === 'pay')) {
    const { findPuzzle } = await import('../puzzles/index.ts')
    const seed = findPuzzle(p.id)!
    if (isDeepStrictEqual({ ...p, solutionVersion: seed.solutionVersion }, { ...seed, moves: seed.moves.filter(m => m.kind !== 'pay') })) return seed
  }
  return migrateSolution(p)
}

export function puzzleSolution(p: PublishedPuzzle, line = 0, edition?: string): Tape {
  return demonstrate(p, line, edition)
}

function demonstrate(p: PublishedPuzzle, line: number, edition?: string, audit?: Audit): Tape {
  // Community editions use the draft ID only for the seed. Keep their tapes
  // out of the shared cache and bound the size of any one demonstration.
  const key = edition ? '' : JSON.stringify([line, p])
  const saved = demonstrations.get(key)
  if (saved) return saved
  const id = line ? p.id + ' · line ' + (line + 1) : p.id
  const { moves, replies } = puzzleLine(p, line)
  const { corp, runner } = puzzleDecks(p)
  const game = new Match(puzzleSeed(p), corp, runner, undefined, { ...p, id: edition ?? p.id, replay: true })
  if (game.winner) throw Error(id + ' starts with the game already over')
  const plan = puzzlePlan(p, line)
  const memory: Memory = game.publicQuestions ? {} : { legacyPriority: true }
  const seat = () => withoutPlans(privateBoard(game.project(p.side, false), p.side))
  const views = [seat()]
  let bytes = edition ? Buffer.byteLength(JSON.stringify(views[0])) : 0
  const facts: PlaybackMove[] = [{ kind: 'opening' }]
  const decisionMessages = [msg('Starting position')]
  let index = 0
  while (!game.winner) {
    const side = game.actingSeat
    if (side === p.side) {
      if (audit?.draft && index === moves.length) {
        audit.cursor = views.at(-1)!
        break
      }
      const step = moves[index++]
      const v = views.at(-1)!
      const { action, record, plan } = puzzleChoice(v, step, id + ' · step ' + index, key => game.playbackMode(side, key))
      audit?.choices.push(record)
      const resolved = resolvedMove(record, game.apply(side, action.key, plan))
      facts.push(resolved)
      decisionMessages.push(joinMessages([msg(side), resolved !== record || plan?.fundingPlan || plan?.breakPlan
        ? moveMessage(resolved) : decisionMessage(v, action)]))
    } else {
      if (views.length > moves.length + 100) throw Error('Opponent stalled in ' + id)
      facts.push({ kind: 'private', actor: side })
      decisionMessages.push(msg(side === 'corp' ? 'corp decision' : 'runner decision'))
      const v = game.project(side)
      const key = puzzleReply(v, plan, memory, () => game.project('omni'), id) ?? choose(v, 'hard', memory, undefined, false)
      if (audit) {
        const record = playedMove(v, key, {}, side, game.playbackMode(side, key))
        if (record.kind !== 'pass') audit.choices.push(record)
      }
      game.apply(side, key)
    }
    const view = seat()
    if (edition) {
      bytes += Buffer.byteLength(JSON.stringify(view))
      check(bytes <= 16 * 1024 * 1024, 'This puzzle is too large. Shorten the solution, notes or card lists.')
    }
    views.push(view)
  }
  if ((!audit?.cursor && game.winner !== p.side) || index !== moves.length) throw Error('Invalid solution for ' + id)
  if ((memory.puzzle?.next ?? 0) !== (replies?.length ?? 0)) throw Error('Unplayed reply in ' + id)
  if (audit) audit.result = game.project('omni')
  const tape: Tape = { formatVersion: replayFormatVersion, version, perspective: p.side, branch: 0, views, moves: facts, decisions: decisionMessages.map(english), decisionMessages }
  if (edition) return tape
  if (demonstrations.size >= 24) demonstrations.delete(demonstrations.keys().next().value!)
  demonstrations.set(key, tape)
  return tape
}
