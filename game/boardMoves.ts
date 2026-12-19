import type { Match } from './engine.ts'
import type { BoardPlan } from './protocol.ts'
import type { Action, MovePlan, View } from './types.ts'
import { InvalidPick } from './engine/errors.ts'
import { archivesMoves } from './archivesMoves.ts'
import { gripBreakMoves } from './gripBreak.ts'
import { boardEvents } from './engine/eventWindow.ts'

export function runnerShortcut(plan?: BoardPlan) {
  return !!(plan?.runServer || plan?.iceHost || plan?.rigHost || plan?.gripBreak || plan?.archives)
}

// Check the offer before playing the first move. A puzzle can reach
// the same decision with different targets or a different strength cost.
export function targetProblem(play: Action | undefined, { runServer, iceHost, rigHost }: BoardPlan) {
  if (!play?.card) return 'Choose a card to play.'
  if (runServer) return play.runTargets?.includes(runServer) ? undefined : 'That card cannot run this server.'
  if (rigHost) return play.rigHosts?.some(h => h.uid === rigHost) ? undefined : 'That card cannot be hosted here.'
  if (!iceHost || !play.iceHosts?.includes(iceHost)) return 'That card cannot be hosted on this ice.'
}

export function checkTargetCard(play: Action | undefined, plan: BoardPlan): asserts play is Action {
  const problem = targetProblem(play, plan)
  if (problem) throw new InvalidPick(problem)
}

function targetFollowUp(before: View, next: View, play: Action, { runServer, iceHost, rigHost }: BoardPlan) {
  if (next.run || next.focus?.uid !== play.card) return
  if (runServer && (next.runSource?.uid !== play.card ||
      boardEvents(before, next).some(e => e.kind === 'run' && e.start))) return
  const choices = next.actions.filter(a => runServer
    ? a.pickPurpose === 'run' && a.mode === runServer && !a.secondary
    : a.pickPurpose === (rigHost ? 'host' : 'hostOnIce') && a.card === (rigHost ?? iceHost))
  if (choices.length === 1) return choices[0].key
}

// The caller applies each yield before advancing the generator. No pending
// target or unspent grip card survives an intervening question.
export function* boardMoves(game: Match, key: string, plan: BoardPlan = {}, guided = false):
  Generator<{ key: string; plan?: MovePlan }> {
  if (plan.archives) {
    if (guided || Object.keys(plan).length !== 1 || !plan.archives.quote ||
        plan.archives.quote !== game.archivesQuote()) throw new InvalidPick('Invalid card selection')
    yield* archivesMoves(game, key, plan.archives.picks)
  } else if (plan.gripBreak) yield* gripBreakMoves(game, key, plan.gripBreak)
  else if (plan.runServer || plan.iceHost || plan.rigHost) {
    const before = game.project('runner', false, false)
    const play = before.actions.find(a => a.key === key)
    checkTargetCard(play, plan)
    yield { key }
    if (guided || game.winner || game.actingSeat !== 'runner') return
    const follow = targetFollowUp(before, game.project('runner', false, false), play, plan)
    if (follow) yield { key: follow }
  } else yield { key, plan }
}
