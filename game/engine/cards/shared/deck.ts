import type { Game, Piece } from '../../api.ts'
import * as L from '../../logMessages.ts'
import { publicCard } from '../../projection.ts'

// Pre-versioned matches offered "Shuffle only" even on unrestricted
// searches. The pool survives menu upgrades between paying and searching.
export const legacyRDSearch = (g: Game) => (g.cardPoolVersion ?? 4) < 5

// CR 8.7.2–3. Set the found cards aside, shuffle the rest of R&D, then
// resume the instruction. A search with no result still shuffles.
export function searchToHQ(g: Game, found: Piece[], reveal: boolean, firstPool = 5) {
  const legacy = (g.cardPoolVersion ?? 4) < firstPool
  if (!legacy) {
    for (const t of found) g.move(t, 'other')
    g.shuffle('corp')
  }
  if (reveal && found.length) g.revealCards('corp', found)
  for (const t of found) g.move(t, 'hand')
  if (legacy) g.shuffle('corp')
}

// Describe a deliberate placement, not a shuffle or an ordering of private
// cards. A prior reveal of several candidates doesn't identify the chosen one.
export function placeOnDeck(g: Game, p: Piece, end: 'top' | 'bottom', actor = p.owner) {
  const card = publicCard(p) ? L.card(p) : L.msg('a card')
  g.move(p, 'deck')
  if (p.zone !== 'deck') return
  const deck = g[p.owner].deck
  if (end === 'bottom') deck.push(deck.shift()!)
  const server = L.msg('R&D')
  const effect = p.owner === 'runner'
    ? L.text(end === 'top' ? 'Runner puts {card} on top of the stack' : 'Runner puts {card} on the bottom of the stack', { card })
    : actor === 'corp'
      ? L.text(end === 'top' ? 'Corp puts {card} on top of {server}' : 'Corp puts {card} on the bottom of {server}', { card, server })
      : L.text(end === 'top' ? 'Runner puts {card} on top of {server}' : 'Runner puts {card} on the bottom of {server}', { card, server })
  g.report({ kind: 'order', side: p.owner }, L.line(actor, 'other', effect, ...g.attribution()))
}
