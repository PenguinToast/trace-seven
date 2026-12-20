import type { CardContext, Definition, Flow, Game, Piece, RezPayment } from '../../api.ts'
import { ask, publishRez } from '../../effects.ts'
import { cardName, joinMessages, msg } from '../../messages.ts'
import { def } from '../../pieces.ts'

// A replacement of an additional cost doesn't count as a forfeited agenda.
// Preserve the original choice identifiers and purpose on existing boards.
export const forfeitable = (g: Game) => [
  ...g.corp.scored.filter(t => !t.marks.noForfeit),
  ...g.activeCards('corp').filter(t => t.rezzed && def(t).replacesForfeit && !g.mod('corpCannotTrash', t)),
]
export function offerForfeit({ g, p }: CardContext, verb?: 'Forfeit') {
  const pieces = forfeitable(g)
  const replacement = pieces.find(t => t.zone === 'installed')
  const prompt = msg('Forfeit an agenda')
  return replacement
    ? g.pick('corp', joinMessages([prompt, msg('Trash {0}', cardName(replacement))], ' / '), pieces, false, p)
    : g.pick('corp', prompt, pieces, false, p, { purpose: 'forfeit', verb })
}
export function forfeiture(card: string, choose = 'forfeit-agenda', verb?: 'Forfeit'): Definition {
  const offer = (data: CardContext) => offerForfeit(data, verb)
  function* settle(_data: CardContext, chosen: Piece | undefined): Flow<RezPayment> {
    return publishRez({ kind: chosen!.zone === 'installed' ? 'trash' : 'forfeit', card: chosen! })
  }
  const forfeit = choose === 'agenda-to-forfeit'
    ? ask({ card: 'archer', choose: 'agenda-to-forfeit' }, offer, settle)
    : ask({ card, choose: 'forfeit-agenda' }, offer, settle)
  return {
    rezRestriction: (g, _p, d) => d === Infinity || forfeitable(g).length ? undefined : msg('Forfeit an agenda'),
    additionalRezCost: (g, p) => forfeit({ g, p }),
  }
}
