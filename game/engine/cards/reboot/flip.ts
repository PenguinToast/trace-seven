import { cards } from '../../../catalog.ts'
import type { Game, Piece } from '../../api.ts'
import * as L from '../../logMessages.ts'

// A flip keeps the installation, counters and host. When leaving play,
// the reverse's front definition restores the design used by the deck.
export function flip(g: Game, p: Piece, id: string) {
  p.id = id
  p.card = cards[id]
  g.logBoard({ kind: 'flip', uid: p.uid }, L[p.owner](L.card(p)), p)
}
