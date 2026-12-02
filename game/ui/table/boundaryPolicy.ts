import { ended } from '../../heist/model.ts'
import { retiredChapter, type Brief } from '../../protocol.ts'

export type BoundaryStyle = 'handshake' | 'crosscut'
export type Moment = 'opening' | 'result'

// An early flatline or concession is the end of the entire heist. Use the
// same terminal predicate as the safehouse so the transition matches the CTA.
export function boundaryStyle(b: Pick<Brief, 'runId' | 'lesson' | 'puzzle' | 'chapter' | 'campaign' | 'heist' | 'winner' | 'reason'>, moment: Moment): BoundaryStyle | undefined {
  if (b.puzzle || b.lesson || b.runId === 'lessons') return
  if (b.heist) return b.heist.job === 'hq' || (moment === 'result' && ended(b)) ? 'crosscut' : 'handshake'
  if ((b.chapter && !retiredChapter(b)) || moment === 'opening') return 'crosscut'
  return 'handshake'
}
