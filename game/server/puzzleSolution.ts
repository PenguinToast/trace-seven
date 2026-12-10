import { choose, type Memory } from '../ai.ts'
import { playedMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { english, joinMessages, msg } from '../engine/messages.ts'
import { decisionLabel, decisionMessage } from '../decisionLabels.ts'
import { Match } from '../engine.ts'
import { replayFormatVersion, type Tape } from '../protocol.ts'
import type { PublishedPuzzle } from '../puzzles/types.ts'
import { puzzleDecks, puzzleSeed } from '../puzzles/setup.ts'
import { version } from '../version.ts'
import { privateBoard, withoutPreparation } from './model.ts'

// A corrected playback caption must invalidate the old tape. Bound the cache
// independently of the size of the catalog, and never cache player attempts.
const demonstrations = new Map<string, Tape>()

export function puzzleSolution(p: PublishedPuzzle): Tape {
  const key = JSON.stringify(p)
  const saved = demonstrations.get(key)
  if (saved) return saved
  const { id, moves } = p
  const { corp, runner } = puzzleDecks(p)
  const game = new Match(puzzleSeed(p), corp, runner, undefined, p)
  if (game.winner) throw Error(id + ' starts with the game already over')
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
      const [label, copy] = Array.isArray(step) ? step : [step, 1]
      const action = v.actions.filter(a => decisionLabel(v, a) === label)[copy - 1]
      if (!action) {
        const problem = step ? 'Unknown move ' + JSON.stringify(step) : 'Incomplete solution'
        const options = v.actions.map(a => JSON.stringify(decisionLabel(v, a)))
        throw Error(id + ' · ' + problem + ' at step ' + index + '. Choose from ' + options.join(', '))
      }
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
  if (demonstrations.size >= 24) demonstrations.delete(demonstrations.keys().next().value!)
  demonstrations.set(key, tape)
  return tape
}
