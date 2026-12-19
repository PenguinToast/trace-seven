/** Delayed outcomes for training only. Never exposed by project() or a policy request. */
import { Match } from '../../engine.ts'
import type { Piece, Run } from '../../engine/api.ts'
import type { StructuredLog } from '../../engine/logMessages.ts'
import type { ActionOrigin } from '../../engine/logOrigin.ts'
import type { EventRef } from '../../engine/transcript.ts'
import type { Action, BoardDetail, PlayEvent, Side } from '../../types.ts'

type Outcome = [prompt: number, first: number, second: number]

export class MilestoneMatch extends Match {
  private clock = { corp: 0, runner: 0 }
  private agendas: { piece: Piece; turn: number; row: Outcome }[] = []
  private attacks: { index: number; run: Run }[] = []
  private starting?: { index: number; server: string; turn: number }

  // Called *after* inference. Keep physical references because shuffles and
  // public reveals can change a handle, and multiple copies share a title.
  selected(side: Side, action: Action, voluntary: boolean, basic: boolean) {
    const index = this.clock[side]++
    if (side === 'runner' && basic) this.starting = undefined
    if (!voluntary) return
    if (side === 'runner') {
      if (basic && action.kind === 'run' && action.server)
        this.starting = { index, server: action.server, turn: this.turn }
      return
    }
    if (!action.card || (action.kind !== 'play' && action.kind !== 'advance')) return
    const pieces = action.kind === 'play' ? this.corp.hand : this.installed('corp')
    const piece = pieces.find(p => p.uid === action.card)
    if (piece?.card.type === 'agenda')
      this.agendas.push({ piece, turn: this.turn, row: [index, 0, 0] })
  }

  override report(event: PlayEvent, text: StructuredLog, audience?: undefined, detail?: BoardDetail, origin?: ActionOrigin): EventRef
  override report(event: PlayEvent, text: StructuredLog, audience?: Side, detail?: BoardDetail, origin?: ActionOrigin): EventRef | undefined
  override report(event: PlayEvent, text: StructuredLog, audience?: Side, detail?: BoardDetail, origin?: ActionOrigin) {
    // Capture even a run that begins and finishes in one engine step.
    if (event.kind === 'run' && event.start && this.starting) {
      const { index, server, turn } = this.starting
      if (this.run && !this.run.source && turn === this.turn && server === event.start.server)
        this.attacks.push({ index, run: this.run })
      this.starting = undefined
    }
    if (event.kind === 'score' || event.kind === 'steal') {
      for (const { piece, turn, row } of this.agendas ?? []) {
        // A round starts on the Corp turn. Include the intervening Runner
        // turn and the next Corp turn, ending earlier at game termination.
        if (this.turn > turn + 1 || (this.turn === turn + 1 && this.active === 'runner')) continue
        if (piece.uid === event.uid) row[event.kind === 'score' ? 1 : 2] = 1
      }
    }
    return super.report(event, text, audience, detail, origin)
  }

  outcomes(): Record<Side, Outcome[]> | undefined {
    if (!this.winner) return
    return {
      corp: this.agendas.map(a => a.row),
      runner: this.attacks.map(({ index, run }) => [index, +(run.accessed > 0), +(run.stolen > 0)]),
    }
  }
}
