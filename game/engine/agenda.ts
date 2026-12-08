import type { Game, Piece } from './api.ts'
import * as L from './logMessages.ts'

export function* forfeit(g: Game, p: Piece) {
  g.move(p, 'other')
  p.marks.removed = 1
  g.report({ kind: 'forfeit', side: 'corp', id: p.id, uid: p.uid }, L.line('corp', 'score', L.text('Corp forfeits {card}', { card: L.card(p.card.title) })))
  yield* g.emit('forfeit', p)
}
