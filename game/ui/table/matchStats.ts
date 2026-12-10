import { advanceTotals, finishTotals, type MatchTotals, type TotalsState } from '../../engine/matchStats.ts'
import { rival, type Tape } from '../../protocol.ts'
import type { Side } from '../../types.ts'

export type AgendaMoment = {
  step: number
  turn: number
  side: Side
  id: string
  points?: number
  server?: string
}
export type MatchStats = MatchTotals & { agendas: AgendaMoment[] }

// A Tape follows a single branch. Keep playback indexes, never database
// revisions or transcript ordinals, as destinations for replay jumps.
export function matchStats(tape: Tape): MatchStats | undefined {
  const { views, perspective } = tape
  if (!views.at(-1)?.winner) return
  const agendas: AgendaMoment[] = []
  const moves = tape.moves?.length === views.length ? tape.moves : undefined
  let state: TotalsState | undefined
  for (const [step, view] of views.entries()) {
    const before = views[step - 1]
    if (perspective !== 'omni' && view.side !== perspective) return
    if (before && (before.winner || view.turn < before.turn ||
        (before.logCount !== undefined && view.logCount !== undefined && view.logCount < before.logCount))) return
    state = advanceTotals(state, view, moves?.[step], (e, turn) => {
      const server = view.servers.find(s => s.id === e.from) ?? before?.servers.find(s => s.id === e.from)
      agendas.push({ step, turn, side: e.side, id: e.id, points: e.points, server: server?.label })
    })
  }
  if (!state) return
  // A seat recording can only disclose the opponent's supplied aggregates.
  const clicks = perspective === 'omni' ? state.clicks : { ...state.clicks, [rival(perspective)]: tape.opponentClicks }
  return { ...finishTotals(state, clicks), agendas }
}
