import { eventByRef, eventRewind } from '../../engine/eventWindow.ts'
import { advanceTotals, finishTotals, type MatchTotals, type ScoreEvent, type TotalsState } from '../../engine/matchStats.ts'
import { statSource, type Message } from '../../engine/messages.ts'
import type { BasicClicks } from '../../engine/playbackMove.ts'
import { rival, type Tape } from '../../protocol.ts'
import type { Side } from '../../types.ts'

export type AgendaMoment = {
  step: number
  turn: number
  side: Side
  kind: ScoreEvent['kind'] | 'points'
  id?: string
  sources?: Message
  points?: number
  server?: string
  decisive?: boolean
}
export type MatchStats = MatchTotals & { agendas: AgendaMoment[] }

export const pointAction = {
  score: 'Scored', steal: 'Stolen', addToScore: 'Added to score area', forfeit: 'Forfeited', points: 'Agenda points',
} as const
export const pointsLabel = (n: number | undefined) =>
  n === undefined ? '◆' : (n > 0 ? '+' : n < 0 ? '−' : '') + Math.abs(n)

export function momentAt(agendas: AgendaMoment[], step: number) {
  return agendas.findLast(a => a.step === step && a.decisive) ?? agendas.findLast(a => a.step === step)
}

// A Tape follows a single branch. Keep playback indexes, never database
// revisions or transcript ordinals, as destinations for replay jumps.
export function matchStats(tape: Tape, opponentClicks?: BasicClicks): MatchStats | undefined {
  const { views, perspective } = tape
  if (!views.at(-1)?.winner) return
  const agendas: AgendaMoment[] = []
  const moves = tape.moves?.length === views.length ? tape.moves : undefined
  let state: TotalsState | undefined
  for (const [step, view] of views.entries()) {
    const before = views[step - 1]
    if (perspective !== 'omni' && view.side !== perspective) return
    if (before && (before.winner || view.turn < before.turn || eventRewind(before, view))) return
    const move = moves?.[step]
    if (before && move?.kind === 'preference') continue
    const win = view.agendaWin
    state = advanceTotals(state, view, move, (e, turn) => {
      const from = e.kind !== 'forfeit' && e.from
      const server = view.servers.find(s => s.id === from) ?? before?.servers.find(s => s.id === from)
      const decisive = (e.kind === 'score' || e.kind === 'steal') && e.side === view.winner && e.id === win?.source &&
        (win.event !== undefined ? eventByRef(view, win.event) === e : win.at === undefined || e.at === win.at)
      agendas.push({ step, turn, kind: e.kind, side: e.side, id: e.id, points: e.points, server: server?.label,
        ...(decisive && { decisive }) })
    })
    // Decision-local changes already exclude the score events above. A
    // delayed bonus belongs here even if its source was stolen turns ago.
    for (const change of view.statChanges ?? []) {
      if (change.stat !== 'points' || change.to === change.from) continue
      const { cause, side } = change
      const event = cause.kind === 'event' ? eventByRef(view, cause.event) : undefined
      const id = cause.kind === 'card' ? cause.id :
        cause.kind === 'event' ? (event && 'id' in event ? event.id : undefined) ?? change.action?.id : undefined
      agendas.push({ step, turn: view.turn, kind: 'points', side, points: change.to - change.from,
        ...(id ? { id } : { sources: statSource(change) }) })
    }
  }
  if (!state) return
  // A seat recording can only disclose the opponent's supplied aggregates.
  const clicks = perspective === 'omni' ? state.clicks : { ...state.clicks, [rival(perspective)]: opponentClicks }
  return { ...finishTotals(state, clicks), agendas }
}
