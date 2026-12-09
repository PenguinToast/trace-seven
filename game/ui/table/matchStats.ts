import { boardEvents } from '../../engine/logWindow.ts'
import type { Tape } from '../../protocol.ts'
import type { Side, View } from '../../types.ts'

export type TurnSample = {
  step: number
  turn: number
  side: Side
  points: Record<Side, number>
  credits: Record<Side, number>
}
export type AgendaMoment = {
  step: number
  turn: number
  side: Side
  id: string
  points?: number
  server?: string
}
type SeatTotals = {
  spent: number
  nonPool: number
  draws: number
  installs: number
  plays: number
  agendas: number
}
type SeatStats = Partial<SeatTotals> & { peakCredits: number; basicDraw?: number; basicCredit?: number }
export type MatchStats = Record<Side, SeatStats> & {
  turns: TurnSample[]
  agendas: AgendaMoment[]
  runs?: number
  successfulRuns?: number
  fired?: number
  broken?: number
}

const seatTotals = (): SeatTotals => ({ spent: 0, nonPool: 0, draws: 0, installs: 0, plays: 0, agendas: 0 })
const sample = ({ turn, active, corp, runner }: View, step: number): TurnSample => ({
  step, turn, side: active,
  points: { corp: corp.points, runner: runner.points },
  credits: { corp: corp.credits, runner: runner.credits },
})

// Private moves carry only an actor. A mandatory draw and a basic draw
// can leave the same public receipt, so never guess the missing input.
function basicActions(tape: Tape, side: Side) {
  if ((tape.perspective !== 'omni' && tape.perspective !== side) ||
      tape.moves?.length !== tape.views.length) return
  let basicDraw = 0, basicCredit = 0
  for (const move of tape.moves) {
    if (move.kind === 'opening' || move.actor !== side) continue
    if (move.kind === 'legacy' || move.kind === 'private') return
    if (move.kind === 'draw') basicDraw++
    if (move.kind === 'credit') basicCredit++
  }
  return { basicDraw, basicCredit }
}

// A Tape follows a single branch. Keep playback indexes, never database
// revisions or transcript ordinals, as destinations for replay jumps.
export function matchStats(tape: Tape): MatchStats | undefined {
  const { views, perspective } = tape
  if (!views.at(-1)?.winner) return
  const totals = { corp: seatTotals(), runner: seatTotals() }
  const result: MatchStats = {
    corp: { peakCredits: views[0].corp.credits, ...basicActions(tape, 'corp') },
    runner: { peakCredits: views[0].runner.credits, ...basicActions(tape, 'runner') },
    turns: [], agendas: [],
  }
  let detailed = true, runs = 0, successfulRuns = 0, broken = 0, fired = 0
  const cascades = new Map<number, number>()
  for (const [step, view] of views.entries()) {
    const before = views[step - 1], next = views[step + 1]
    if (perspective !== 'omni' && view.side !== perspective) return
    if (before && (before.winner || view.turn < before.turn ||
        (before.logCount !== undefined && view.logCount !== undefined && view.logCount < before.logCount))) return
    if (!view.receipts || view.logCount === undefined ||
        view.logCount - (before?.logCount ?? 0) > view.log.length) detailed = false

    for (const side of ['corp', 'runner'] as const)
      result[side].peakCredits = Math.max(result[side].peakCredits, view[side].credits)
    if (!step || !next || (view.turn > 0 && (view.turn !== next.turn || view.active !== next.active)))
      result.turns.push(sample(view, step))

    // Both hands share one transcript even when the deciding seat flips.
    const previous = before && before.side !== view.side ? { ...before, side: view.side } : before
    const events = previous ? boardEvents(previous, view) : view.events ?? []
    // A single decision may include the last mulligan and the first
    // mandatory draw. The turn divider separates them in this transcript.
    const header = view.turn !== before?.turn ? view.logMessages?.findLastIndex(m => m.turn === view.turn) : undefined
    const boundary = header !== undefined && header >= 0 && view.logCount !== undefined
      ? view.logCount - view.log.length + header + 1 : 0
    for (const e of events) {
      const turn = e.at < boundary ? before?.turn ?? 0 : view.turn
      if (e.kind === 'draw' && turn > 0) totals[e.side].draws += e.count
      if (e.kind === 'install') totals[e.side].installs++
      if (e.kind === 'play') totals[e.side].plays++
      if (e.kind === 'run') {
        if (e.start) runs++
        if (e.break) broken += e.break.indices.length
      }
      if (e.kind === 'successfulRun') successfulRuns++
      if ((e.kind === 'score' && e.side === 'corp') || (e.kind === 'steal' && e.side === 'runner')) {
        totals[e.side].agendas++
        const server = view.servers.find(s => s.id === e.from) ?? before?.servers.find(s => s.id === e.from)
        result.agendas.push({ step, turn, side: e.side, id: e.id, points: e.points, server: server?.label })
      }
    }

    // Payments are per decision. Identical debits can be separate costs.
    // Hosted withdrawals, involuntary losses and expiry have no paid marker.
    for (const r of view.resources ?? []) {
      if (r.reason !== 'paid' || r.amount >= 0 || !['credits', 'storedCredits', 'runCredits'].includes(r.kind)) continue
      totals[r.side].spent -= r.amount
      if (r.kind !== 'credits') totals[r.side].nonPool -= r.amount
    }
    // An open cascade can span decisions and insert rows. Count how many
    // instructions started firing in each sequence, including a lethal one.
    for (const c of view.cascades ?? []) {
      const count = c.rows.filter(r => r.status === 'fired' || r.status === 'resolving').length
      const seen = cascades.get(c.seq) ?? 0
      if (count > seen) {
        fired += count - seen
        cascades.set(c.seq, count)
      }
    }
  }
  // Old recordings can still show observed balances, scores and individual
  // awards. Without complete receipts, missing events must not look like zero.
  if (detailed) {
    Object.assign(result.corp, totals.corp)
    Object.assign(result.runner, totals.runner)
    Object.assign(result, { runs, successfulRuns, broken, fired })
  }
  return result
}
