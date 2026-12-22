// Modern positions have independent per-seat event ordinals. Copy only
// new events and this decision's payments into the native accumulator.
import { createRequire } from 'node:module'
import type { StatsView, TotalsState } from '../engine/matchStats.ts'
import type { PlaybackMove } from '../engine/playbackMove.ts'
import type { Side } from '../types.ts'

// Each scorecard contains a cursor and turn, four basic-click counters,
// six counters for each seat and four run totals. Any cascade checkpoints
// follow both cards as triples of viewer offset, sequence and fired count.
const width = 22, fixed = 2 * width
const offset = (side: Side) => side === 'corp' ? 0 : width
type Advance = (prior: Float64Array, priorLength: number, input: Float64Array, length: number,
  output: Float64Array, capacity: number) => number

function write(input: Float64Array, start: number, view: StatsView, from: number) {
  const events = view.events
  const size = events?.length ?? 0
  const total = view.eventCount!
  input[start] = view.turn
  input[start + 1] = total
  input[start + 2] = size
  input[start + 3] = view.receipts ? 1 : 0
  let at = start + 5
  for (let i = from < 0 ? 0 : Math.max(0, size - (total - from)); i < size; i++) {
    const e = events![i]
    let kind: number, side = 0, amount = 0
    switch (e.kind) {
      case 'turn': kind = 1; amount = e.turn; break
      case 'draw': kind = 2; side = +(e.side === 'runner'); amount = e.count; break
      case 'install': kind = 3; side = +(e.side === 'runner'); break
      case 'play': kind = 4; side = +(e.side === 'runner'); break
      case 'score': kind = 5; side = +(e.side === 'runner'); break
      case 'steal': kind = 6; side = +(e.side === 'runner'); break
      case 'run': kind = 7; side = e.start ? 1 : 0; amount = e.break?.indices.length ?? 0; break
      case 'successfulRun': kind = 8; break
      default: continue
    }
    input[at++] = kind
    input[at++] = side
    input[at++] = amount
  }
  if (view.resources) for (const r of view.resources) {
    if (r.reason !== 'paid' || (r.kind !== 'credits' && r.kind !== 'storedCredits' && r.kind !== 'runCredits')) continue
    input[at++] = r.kind === 'credits' ? 9 : 10
    input[at++] = +(r.side === 'runner')
    input[at++] = r.amount
  }
  if (view.cascades) for (const c of view.cascades) {
    let count = 0
    for (const row of c.rows) if (row.status === 'fired' || row.status === 'resolving') count++
    input[at++] = 11
    input[at++] = c.seq
    input[at++] = count
  }
  input[start + 4] = at - start - 5
  return at
}

function load(path: string) {
  const { dlopen } = createRequire(import.meta.url)('bun:ffi')
  const advance: Advance = dlopen(path, {
    trace7_counts: { args: ['buffer', 'u32', 'buffer', 'u32', 'buffer', 'u32'], returns: 'u32' },
  }).symbols.trace7_counts
  const opening = new Float64Array(fixed)
  const input = new Float64Array(8192)
  return (previous: Float64Array | undefined, { corp, runner }: Record<Side, StatsView>, move: PlaybackMove) => {
    if (corp.eventCount === undefined || runner.eventCount === undefined) return
    const prior = previous ?? opening
    input[0] = move.kind === 'draw' ? 1 : move.kind === 'credit' ? 2 :
      move.kind === 'legacy' || move.kind === 'private' ? 3 : 0
    input[1] = +(move.kind !== 'opening' && move.actor === 'runner')
    const next = write(input, 2, corp, previous?.[0] ?? -1)
    const length = write(input, next, runner, previous?.[width] ?? -1)
    if (length > input.length) return
    // Parent counters may be reused on a different branch.
    const output = new Float64Array(fixed + 3 * ((corp.cascades?.length ?? 0) + (runner.cascades?.length ?? 0)))
    const used = advance(prior, prior.length, input, length, output, output.length)
    if (used) return used === output.length ? output : output.subarray(0, used)
  }
}

export const nativeScores = process.versions.bun && process.env.TRACE7_NATIVE_RECORD
  ? load(process.env.TRACE7_NATIVE_RECORD) : undefined

export function cursor(state: Float64Array, side: Side) {
  const i = offset(side)
  return { eventCount: state[i], turn: state[i + 1] }
}

function unpack(state: Float64Array, side: Side): TotalsState {
  const base = offset(side)
  const seat = (i: number) => ({
    spent: state[i], nonPool: state[i + 1], draws: state[i + 2],
    installs: state[i + 3], plays: state[i + 4], agendas: state[i + 5],
  })
  const clicks = (i: number) => ({ basicDraw: state[i], basicCredit: state[i + 1] })
  const result: TotalsState = { ...cursor(state, side), clicks: {
    ...(state[base + 2] >= 0 && { corp: clicks(base + 2) }),
    ...(state[base + 4] >= 0 && { runner: clicks(base + 4) }),
  } }
  if (state[base + 6] >= 0) result.details = {
    corp: seat(base + 6), runner: seat(base + 12), runs: state[base + 18],
    successfulRuns: state[base + 19], broken: state[base + 20], fired: state[base + 21],
  }
  for (let i = fixed; i < state.length; i += 3)
    if (state[i] === base) (result.cascades ??= {})[state[i + 1]] = state[i + 2]
  return result
}

// Expand only at the finish or on a transition to a legacy event window.
export function expandCounts(state: Float64Array) {
  return { corp: unpack(state, 'corp'), runner: unpack(state, 'runner') }
}
