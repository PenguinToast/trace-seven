import { isDeepStrictEqual } from 'node:util'
import { choose, type Memory } from '../ai.ts'
import { moveMessage, type PlaybackMove } from '../engine/playbackMove.ts'
import { english, joinMessages, msg } from '../engine/messages.ts'
import { decisionMessage } from '../decisionLabels.ts'
import { Match } from '../engine.ts'
import { replayFormatVersion, type Tape } from '../protocol.ts'
import type { PublishedPuzzle } from '../puzzles/types.ts'
import { puzzleDecks, puzzleSeed } from '../puzzles/setup.ts'
import { version } from '../version.ts'
import { privateBoard, withoutPreparation } from './model.ts'
import { puzzleChoice, puzzleLine, puzzlePlan, puzzleReply } from './puzzleMoves.ts'

// An edited demonstration must invalidate the old tape. Bound the cache
// independently of the size of the catalog, and never cache player attempts.
const demonstrations = new Map<string, Tape>()

// Two original database seeds spent hosted credits automatically. Supply
// their recorded payments only for playback of those exact positions and
// lines. New submissions still have to specify every decision.
export async function publishedSolution(p: PublishedPuzzle, line?: number) {
  if ((p.id === 'service-entrance' || p.id === 'leapfrog') && !p.moves.some(m => m.kind === 'pay')) {
    const { findPuzzle } = await import('../puzzles/index.ts')
    const seed = findPuzzle(p.id)!
    if (isDeepStrictEqual(p, { ...seed, moves: seed.moves.filter(m => m.kind !== 'pay') })) p = seed
  }
  return puzzleSolution(p, line)
}

export function puzzleSolution(p: PublishedPuzzle, line = 0): Tape {
  const key = JSON.stringify([line, p])
  const saved = demonstrations.get(key)
  if (saved) return saved
  const id = line ? p.id + ' · line ' + (line + 1) : p.id
  const { moves, replies } = puzzleLine(p, line)
  const { corp, runner } = puzzleDecks(p)
  const game = new Match(puzzleSeed(p), corp, runner, undefined, p)
  if (game.winner) throw Error(id + ' starts with the game already over')
  const plan = puzzlePlan(p, line)
  const memory: Memory = {}
  const seat = () => withoutPreparation(privateBoard(game.project(p.side, false), p.side))
  const views = [seat()]
  const facts: PlaybackMove[] = [{ kind: 'opening' }]
  const decisionMessages = [msg('Starting position')]
  let index = 0
  while (!game.winner) {
    const side = game.actingSeat
    if (side === p.side) {
      const step = moves[index++]
      const v = views.at(-1)!
      const { action, record, plan } = puzzleChoice(v, step, id + ' · step ' + index, key => game.playbackMode(side, key))
      facts.push(record)
      decisionMessages.push(joinMessages([msg(side), plan?.fundingPlan ? moveMessage(record) : decisionMessage(v, action)]))
      game.apply(side, action.key, plan)
    } else {
      if (views.length > moves.length + 100) throw Error('Opponent stalled in ' + id)
      facts.push({ kind: 'private', actor: side })
      decisionMessages.push(msg(side === 'corp' ? 'corp decision' : 'runner decision'))
      const v = game.project(side)
      game.apply(side, puzzleReply(v, plan, memory, () => game.project('omni'), id) ?? choose(v, 'hard', memory, undefined, false))
    }
    views.push(seat())
  }
  if (game.winner !== p.side || index !== moves.length) throw Error('Invalid solution for ' + id)
  if ((memory.puzzle?.next ?? 0) !== (replies?.length ?? 0)) throw Error('Unplayed reply in ' + id)
  const tape: Tape = { formatVersion: replayFormatVersion, version, perspective: p.side, branch: 0, views, moves: facts, decisions: decisionMessages.map(english), decisionMessages }
  if (demonstrations.size >= 24) demonstrations.delete(demonstrations.keys().next().value!)
  demonstrations.set(key, tape)
  return tape
}
