import type { Perspective } from '../../protocol.ts'
import type { BoardEvent, View } from '../../types.ts'
import { isCardPick } from './board.ts'

export type DeckPeek = Extract<BoardEvent, { kind: 'look' | 'peek' }>

// The looking player and the owner of the deck can be different. Never
// reconstruct this ordered prefix from an open deck, caption or search.
export function deckPeek(events: readonly BoardEvent[], view: View, perspective?: Perspective) {
  if (perspective && perspective !== view.side) return
  const peek = events.findLast((e): e is DeckPeek =>
    e.kind === 'look' && e.side === view.side && !!e.ids.length ||
    e.kind === 'peek' && e.side !== view.side && e.count > 0)
  if (!peek || view.pickProgress || view.actions.some(isCardPick)) return
  // Several automatic decisions can arrive together. A list titled "Top
  // of R&D" would be misleading after the pile has already changed.
  for (const e of events.slice(events.indexOf(peek) + 1)) {
    if (e.kind === 'order') return
    if (!('side' in e) || e.side !== peek.deck) continue
    if (e.kind === 'shuffle' || e.kind === 'draw' || e.kind === 'mulligan' ||
        ('zone' in e && e.zone === 'deck') || ('from' in e && e.from === 'deck') ||
        ('destination' in e && e.destination === 'deck') || (e.kind === 'sabotage' && e.rd)) return
  }
  return peek
}
