import { choose, type Memory } from '../../ai.ts'
import { Match } from '../../engine.ts'
import type { PublishedPuzzle, PuzzlePlans } from '../../puzzles/types.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { puzzlePlan, puzzleReply } from '../../puzzles/moves.ts'
import { boardMoves } from '../../boardMoves.ts'
import type { Action, Side, View } from '../../types.ts'

const attempts = new WeakMap<Match, { player: Side; memory: Memory; plan?: PuzzlePlans }>()
function respond(g: Match) {
  const { player, memory, plan } = attempts.get(g)!
  for (let n = 0; !g.winner && g.actingSeat !== player; n++) {
    if (n > 50) throw Error('Opponent stalled')
    const view = g.project(g.actingSeat)
    const reply = puzzleReply(view, plan, memory, () => g.project('omni'))
    const key = reply?.key ?? choose(view, 'hard', memory, undefined, false)
    for (const step of boardMoves(g, key, reply?.plan)) g.apply(view.side, step.key, step.plan)
  }
}
export function start(p: PublishedPuzzle, spectators = false, tieBreak = 0) {
  const { corp, runner } = puzzleDecks(p)
  const g = new Match(puzzleSeed(p), corp, runner, undefined, p, spectators)
  attempts.set(g, { player: p.side, memory: {}, plan: puzzlePlan(p, tieBreak) })
  respond(g)
  return g
}
export const yes = (a: Action) => a.answer === true
export const decline = (a: Action) => a.answer === false || a.mode === 'decline'
export const steal = (a: Action) => a.access === 'steal'
export const leave = (a: Action) => a.access === 'leave'

export function move(
  g: Match,
  action: string | RegExp | ((a: Action, v: View) => boolean),
  card?: string,
  server?: string,
) {
  const { player } = attempts.get(g)!
  const v = g.project(player)
  const a = v.actions.find((a) =>
    (!card || (a.access === 'steal' ? v.focus?.id : a.id) === card) && (!server || a.server === server) &&
    (typeof action === 'string' ? a.kind === action : action instanceof RegExp ? action.test(a.label) : action(a, v)),
  )
  if (!a) throw Error('Missing ' + action + ' ' + (card ?? '') + ' in ' + (v.prompt || v.phase) + '\n' +
    v.actions.map((a) => [a.kind, a.id, a.server, a.label].filter(Boolean).join(' · ')).join('\n'))
  g.apply(player, a.key)
  respond(g)
}
