import { winningStealCause } from '../../engine/recordedLinks.ts'
import { ended } from '../../heist/model.ts'
import type { WinCondition } from '../../outcomes.ts'
import type { View } from '../../types.ts'
import { retiredChapter, type Brief, type TableAnimations } from '../../protocol.ts'

export type BoundaryStyle = 'handshake' | 'crosscut'
export type Moment = 'opening' | 'result'

const finales = {
  superdeep_borehole: 'corp', jeitinho: 'runner', flatline: 'corp', exhaustion: 'runner',
} as const satisfies Partial<Record<WinCondition, NonNullable<Brief['winner']>>>
export type Finale = keyof typeof finales | 'deep_dive'
export const finaleMs = (id: Finale) => id === 'jeitinho' ? 2100 : 1760

// Titles and the cards on the board aren't evidence of how a game ended.
export function finaleFor(
  view: Pick<View, 'winner' | 'winCondition' | 'resultAction' | 'resultCause' | 'events' | 'eventCount' | 'agendaWin' | 'logCount' | 'logMessages'>, choices?: TableAnimations,
): Finale | undefined {
  const { winner, winCondition, resultAction, agendaWin } = view
  if (winner === 'runner' && winCondition === 'points' && agendaWin && choices?.runner?.deep_dive === 'Undertow') {
    if (resultAction) return resultAction.kind === 'play' && resultAction.id === 'deep_dive' ? 'deep_dive' : undefined
    // Earlier recordings linked the winning steal to a caption or kept a count.
    if (agendaWin.at === undefined && agendaWin.event === undefined && !view.resultCause)
      return agendaWin.deepDive ? 'deep_dive' : undefined
    const cause = winningStealCause(view)
    if (cause?.kind === 'card' && cause.id === 'deep_dive' && (cause.playEvent || cause.playAt)) return 'deep_dive'
  }
  if (!winner || !winCondition || !Object.hasOwn(finales, winCondition)) return
  const id = winCondition as keyof typeof finales
  if (finales[id] === winner) return id
}

// Chapters can also end by the ordinary points rule. For objective finishes,
// distinguish a point threshold from scoring a card or visiting a server.
export function resultUsesPoints(b: Pick<Brief, 'room' | 'fullGame' | 'mission' | 'lesson'>, condition?: WinCondition) {
  if (b.room || b.fullGame || condition === 'points') return true
  // This lesson borrows the chapter's decks but has no mission tracker.
  if (b.lesson === 'corpFlatline') return false
  return !b.mission || b.mission === 'theft' || b.mission === 'license' || b.mission === 'renew' || b.mission === 'seal'
}

// An early flatline or concession is the end of the entire heist. Use the
// same terminal predicate as the safehouse so the transition matches the CTA.
export function boundaryStyle(b: Pick<Brief, 'runId' | 'lesson' | 'puzzle' | 'chapter' | 'campaign' | 'heist' | 'winner' | 'reason'>, moment: Moment): BoundaryStyle | undefined {
  if (b.winner === 'draw' || b.puzzle || b.lesson || b.runId === 'lessons') return
  if (b.heist) return b.heist.job === 'hq' || (moment === 'result' && ended(b)) ? 'crosscut' : 'handshake'
  if ((b.chapter && !retiredChapter(b)) || moment === 'opening') return 'crosscut'
  return 'handshake'
}
