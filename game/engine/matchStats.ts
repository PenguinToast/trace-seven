import type { BoardEvent, CascadeRow, ResourceChange, Side, View } from '../types.ts'
import { eventOffset, eventsSince } from './logWindow.ts'
import { advanceBasicClicks, type BasicClicks, type PlaybackMove } from './playbackMove.ts'

type SeatTotals = { spent: number; nonPool: number; draws: number; installs: number; plays: number; agendas: number }
type RunTotals = { runs: number; successfulRuns: number; broken: number; fired: number }
type Details = Record<Side, SeatTotals> & RunTotals
export type MatchTotals = Record<Side, Partial<SeatTotals & BasicClicks>> & Partial<RunTotals>

// Typed turn events separate setup from play. Older recordings supply
// that boundary in the structured caption for the start of a turn.
export type StatsView = Pick<View, 'turn' | 'logCount' | 'eventSpan' | 'events' | 'receipts'> & {
  log?: readonly string[]
  logMessages?: readonly { turn?: number }[]
  resources?: readonly Pick<ResourceChange, 'side' | 'reason' | 'kind' | 'amount'>[]
  cascades?: readonly { seq: number; rows: readonly Pick<CascadeRow, 'status'>[] }[]
}

// Each viewer has a separate log cursor. Keep only counts, never moves,
// card identities, transcript text or the previous board.
export type TotalsState = {
  turn: number
  logCount?: number
  offset?: number
  cascades?: Record<number, number>
  clicks: Readonly<Partial<Record<Side, BasicClicks>>>
  details?: Details
}
type Award = Extract<BoardEvent, { kind: 'score' | 'steal' }>
const seat = (): SeatTotals => ({ spent: 0, nonPool: 0, draws: 0, installs: 0, plays: 0, agendas: 0 })
const zeroClicks = Object.freeze({ basicDraw: 0, basicCredit: 0 })

function countClicks(previous: TotalsState | undefined, move: PlaybackMove | undefined) {
  const clicks: Partial<Record<Side, BasicClicks>> = {}
  if (!move) return clicks
  for (const side of ['corp', 'runner'] as const) {
    const counts = advanceBasicClicks(previous ? previous.clicks[side] : zeroClicks, side, move)
    if (counts) clicks[side] = counts
  }
  return clicks
}

// Once a receipt or part of the event window is missing the branch cannot
// provide complete totals. Replay jumps still use visible awards.
function receiptTotals(previous: TotalsState | undefined, view: StatsView, width: number): Details | undefined {
  if (!view.receipts || view.logCount === undefined || view.logCount - (previous?.logCount ?? 0) > width) return
  if (!previous) return { corp: seat(), runner: seat(), runs: 0, successfulRuns: 0, broken: 0, fired: 0 }
  const old = previous.details
  if (old) return { ...old, corp: { ...old.corp }, runner: { ...old.runner } }
}

// Leave the previous counters intact until the new decision commits.
export function advanceTotals(previous: TotalsState | undefined, view: StatsView, move: PlaybackMove | undefined,
  award?: (event: Award, turn: number) => void): TotalsState {
  if (previous && move?.kind === 'preference') return previous
  const { turn, logCount } = view
  const width = view.log?.length || view.logMessages?.length || 0
  const state: TotalsState = { turn, clicks: countClicks(previous, move) }
  if (logCount !== undefined) state.logCount = logCount
  const offset = eventOffset(view)
  if (offset) state.offset = offset
  const totals = receiptTotals(previous, view, view.eventSpan ?? width)
  if (totals) state.details = totals
  if (!totals && !award) return state
  const events = previous ? eventsSince(view, previous.logCount, previous.offset) : view.events ?? []
  // The final mulligan and first mandatory draw can share one move.
  let boundary = 0
  if (turn !== previous?.turn) {
    const start = events.find(e => e.kind === 'turn' && e.turn === turn)
    if (start) boundary = start.at
    else if (logCount !== undefined) {
      // Older recordings stored the turn marker only on the caption.
      const header = view.logMessages?.findLastIndex(m => m.turn === turn) ?? -1
      if (header >= 0) boundary = logCount - width + header + 1
    }
  }
  for (const e of events) {
    const eventTurn = e.at < boundary ? previous?.turn ?? 0 : turn
    if ((e.kind === 'score' && e.side === 'corp') || (e.kind === 'steal' && e.side === 'runner')) {
      if (totals) totals[e.side].agendas++
      award?.(e, eventTurn)
    }
    if (!totals) continue
    if (e.kind === 'draw' && eventTurn > 0) totals[e.side].draws += e.count
    if (e.kind === 'install') totals[e.side].installs++
    if (e.kind === 'play') totals[e.side].plays++
    if (e.kind === 'run') {
      if (e.start) totals.runs++
      if (e.break) totals.broken += e.break.indices.length
    }
    if (e.kind === 'successfulRun') totals.successfulRuns++
  }
  if (!totals) return state
  // Payments are per decision. Identical debits can be separate costs.
  for (const r of view.resources ?? []) {
    if (r.reason !== 'paid' || r.amount >= 0 || !['credits', 'storedCredits', 'runCredits'].includes(r.kind)) continue
    totals[r.side].spent -= r.amount
    if (r.kind !== 'credits') totals[r.side].nonPool -= r.amount
  }
  // The engine publishes every open cascade until it closes. Rows can
  // shift during an interrupt, so count starts rather than row indices.
  for (const c of view.cascades ?? []) {
    const count = c.rows.filter(r => r.status === 'fired' || r.status === 'resolving').length
    const seen = state.cascades?.[c.seq] ?? previous?.cascades?.[c.seq] ?? 0
    totals.fired += Math.max(0, count - seen)
    if (count || seen) (state.cascades ??= {})[c.seq] = Math.max(count, seen)
  }
  return state
}

export function finishTotals(state: TotalsState, clicks = state.clicks): MatchTotals {
  const { corp, runner, ...runs } = state.details ?? {}
  return { corp: { ...clicks.corp, ...corp }, runner: { ...clicks.runner, ...runner }, ...runs }
}
