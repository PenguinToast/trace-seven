import { ended } from '../../heist/model.ts'
import type { WinCondition } from '../../outcomes.ts'
import { retiredChapter, type Brief } from '../../protocol.ts'

export type BoundaryStyle = 'handshake' | 'crosscut'
export type Moment = 'opening' | 'result'

export const boreholeWinMs = 1760
export const boreholeWin = (result: Pick<Brief, 'winner' | 'winCondition'>) =>
  result.winner === 'corp' && result.winCondition === 'superdeep_borehole'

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
  if (b.puzzle || b.lesson || b.runId === 'lessons') return
  if (b.heist) return b.heist.job === 'hq' || (moment === 'result' && ended(b)) ? 'crosscut' : 'handshake'
  if ((b.chapter && !retiredChapter(b)) || moment === 'opening') return 'crosscut'
  return 'handshake'
}
