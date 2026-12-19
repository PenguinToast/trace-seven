import type { Pick } from '../ai/shared.ts'
import type { Match } from '../engine.ts'
import type { Side, View } from '../types.ts'

type Forecast = {
  side: Side
  turn: number
  through: number
  action: string
  reason: string
  credits: number
  clicks: number
  path: string[]
  scores: string[]
  runs: string[]
  steals: { id: string; from?: string }[]
  flatline: boolean
  reset?: boolean
  stackAfter?: number
  dig?: NonNullable<Pick['dig']> & { drawn: (string | null)[] }
}

// Read receipts after applying a decision. Never feed this information back
// to the seat or rescore its choice. More than one path can precede the same score.
export class SequenceEvidence {
  actions = { corp: 0, runner: 0 }
  paths: Forecast[] = []
  #drawing?: Forecast
  #continued?: Forecast
  #resetting = new Set<Forecast>()

  observe(g: Match, v: View, pick: Pick) {
    if (v.active === v.side && v.phase === 'action' && !v.run) {
      this.actions[v.side]++
      this.#resetting.clear()
      // A policy can abandon the second basic draw after seeing the
      // first. Leave that sample incomplete if its next move differs.
      const first = this.#drawing
      this.#continued = first?.dig?.followDraw && first.side === v.side && first.turn === v.turn &&
        pick.action.kind === 'draw' ? first : undefined
      this.#drawing = undefined
    }
    if (pick.sequence?.length) {
      const forecast: Forecast = {
        side: v.side, turn: v.turn, through: v.turn + Number(pick.sequence.includes('next turn')),
        action: pick.action.label, reason: pick.reason, credits: v[v.side].credits, clicks: v[v.side].clicks,
        path: pick.sequence, scores: [], runs: [], steals: [], flatline: false,
      }
      if (pick.dig) {
        forecast.dig = { ...pick.dig, drawn: [] }
        this.#drawing = forecast
      }
      if (pick.objective === 'reset') forecast.reset = false
      this.paths.push(forecast)
    }
    if (!this.paths.length) return
    const due = this.paths.filter(p => p.side === v.active && v.turn <= p.through)
    if (!due.length) return
    const { eventCount, events = [] } = g.transcript.project(v.side)
    const added = eventCount! - v.eventCount!
    if (!(added >= 0 && added <= events.length)) throw Error('Missing sequence receipts')
    for (const p of due) {
      for (let i = events.length - added; i < events.length; i++) {
        const e = events[i]
        if (e.kind === 'score') p.scores.push(e.id)
        if (e.kind === 'steal') p.steals.push({ id: e.id, from: e.from })
        if (e.kind === 'successfulRun' && e.outcome) p.runs.push(e.outcome.server)
        if (p.reset === false && e.kind === 'play' && e.id === p.path.at(-1)) this.#resetting.add(p)
        if (this.#resetting.has(p) && e.kind === 'shuffle' && e.side === p.side) {
          p.reset = true
          p.stackAfter = g[p.side].deck.length
        }
        // Count only the draw being planned. A card that left hand during
        // resolution can lose its handle. Preserve such gaps as unknown.
        if ((p === this.#drawing || p === this.#continued) && p.dig && p.turn === v.turn && e.kind === 'draw' && e.side === p.side) {
          for (let k = 0; k < e.count && p.dig.drawn.length < p.dig.draws; k++)
            p.dig.drawn.push(g[p.side].hand.find(f => f.uid === e.uids?.[k])?.id ?? null)
        }
      }
      if (g.winCondition === 'flatline') p.flatline = true
    }
  }
}
