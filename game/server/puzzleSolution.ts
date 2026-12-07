import { choose, type Memory } from '../ai.ts'
import { playedMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { english, joinMessages, msg } from '../engine/messages.ts'
import { decisionLabel, decisionMessage } from '../decisionLabels.ts'
import { Match } from '../engine.ts'
import { replayFormatVersion, type Tape } from '../protocol.ts'
import { findPuzzle } from '../puzzles/index.ts'
import { puzzleDecks, puzzleSeed } from '../puzzles/setup.ts'
import { solutionMoves } from '../puzzles/solutionMoves.ts'
import { version } from '../version.ts'
import { privateBoard, withoutPreparation } from './model.ts'
import { check } from './validation.ts'

// Only published positions can populate the cache. Never read a player's
// recording, apply a command to their match, or expose Architect's menu.
const demonstrations = new Map<string, Tape>()

export function puzzleSolution(id: string): Tape {
  const saved = demonstrations.get(id)
  if (saved) return saved
  const p = findPuzzle(id)
  const moves = solutionMoves[id]
  check(p && moves, 'This puzzle has no demonstration.')
  const { corp, runner } = puzzleDecks(p)
  const game = new Match(puzzleSeed(p), corp, runner, undefined, p)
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
      if (!step) throw Error('Incomplete solution for ' + id)
      const [label, copy] = typeof step === 'string' ? [step, 1] : step
      const v = views.at(-1)!
      const action = v.actions.filter(a => decisionLabel(v, a) === label)[copy - 1]
      if (!action) throw Error(id + ' · Missing move ' + index + ' · ' + label)
      facts.push(playedMove(v, action.key, {}, side, game.playbackMode(side, action.key)))
      decisionMessages.push(joinMessages([msg(side), decisionMessage(v, action)]))
      game.apply(side, action.key)
    } else {
      if (views.length > moves.length + 100) throw Error('Opponent stalled in ' + id)
      facts.push({ kind: 'private', actor: side })
      decisionMessages.push(msg(side === 'corp' ? 'corp decision' : 'runner decision'))
      game.apply(side, choose(game.project(side), 'hard', memory, undefined, false))
    }
    views.push(seat())
  }
  if (game.winner !== p.side || index !== moves.length) throw Error('Invalid solution for ' + id)
  const tape: Tape = { formatVersion: replayFormatVersion, version, perspective: p.side, branch: 0, views, moves: facts, decisions: decisionMessages.map(english), decisionMessages }
  demonstrations.set(id, tape)
  return tape
}
