import { opponentPaceMode, rival, type Snapshot } from '../protocol.ts'
import type { BoardEvent, Frame, Side, View } from '../types.ts'
import type { Match } from './model.ts'

export function canStepOpponent(m: Match, human: Side) {
  return !!opponentPaceMode(m) && m.seats[human].owner !== 'AI' && m.seats[rival(human)].owner === 'AI'
}

export function opponentSteps(m: Match, human: Side): Snapshot['opponentSteps'] {
  if (!canStepOpponent(m, human)) return
  if (!m.opponentSteps) return 'auto'
  return !m.winner && m.opponentMove?.at === m.revision && !m.opponentMove.pending ? 'paused' : 'step'
}

// Scripted opponent puzzle openings can span several recorded decisions.
// Keep the invitation with the solver's first choice, never the bot's turn.
export function opponentPaceOpening(m: Match, v: View): true | undefined {
  if (m.winner || v.decision !== v.side || opponentPaceMode(m) !== 'solo' || !canStepOpponent(m, v.side)) return
  if (m.puzzle ? m.head === (m.puzzleOpeningThrough ?? 0) : v.phase === 'mulligan' || m.head === 0) return true
}

// Only the player's own event stream can tell them the opponent did
// something. A private look, priority pass or bookkeeping entry cannot.
function visiblePlay(event: BoardEvent) {
  switch (event.kind) {
    case 'order': case 'look': case 'mulligan': case 'turn': case 'resolve': return false
    case 'draw': return event.cause?.kind !== 'rule' || event.cause.rule !== 'turn'
    case 'effect': return !['system', 'audit', 'handLimit', 'funding'].includes(event.type)
    default: return true
  }
}

type PublicBoard = Pick<View, 'eventCount' | 'phase'>

// Called once per recorded decision, before replacing the previous head.
// Remember the visible boundary even in Auto so switching modes can pause
// on the board already on screen. Finish nested choices before stopping.
export function recordOpponentMove(m: Match, actor: Side, before: Record<Side, PublicBoard>, after: Frame, preference: boolean) {
  const bot = m.seats[actor].owner === 'AI' ? actor : rival(actor)
  const human = rival(bot)
  if (!canStepOpponent(m, human)) return
  const last = m.opponentMove
  delete m.opponentMove
  const v = after[human]
  if (m.winner || v.decision !== bot) return
  if (preference) {
    if (last?.at === m.revision - 1) m.opponentMove = { ...last, at: m.revision }
    return
  }
  if (actor !== bot || before[human].phase === 'mulligan') return
  const added = (v.eventCount ?? 0) - (before[human].eventCount ?? 0)
  const continuation = last?.pending && last.at === m.revision - 1
  if (!continuation && !(added > 0 && v.events?.slice(-added).some(visiblePlay))) return
  m.opponentMove = { from: continuation ? last.from : m.head, at: m.revision, ...(v.phase === 'choice' && { pending: true }) }
}
