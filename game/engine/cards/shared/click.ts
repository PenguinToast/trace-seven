import { english, type Message } from '../../messages.ts'
import { abilityOffer, type OfferLabel } from '../../actionTerms.ts'
import type { Definition, Effect, Game, Piece } from '../../api.ts'

type Condition = (g: Game, p: Piece) => boolean
export type ClickLabel = OfferLabel | ((g: Game, p: Piece) => OfferLabel)

// Only a sole click cost can be paid directly from the board. An ability
// with an extra cost or another mode still spends a click in the same way.
export function click(
  label: ClickLabel, badge: Message | undefined, effect: Effect, allowed?: Condition,
  { markUsed, additionalCost, dynamic }: {
    markUsed?: boolean
    additionalCost?: boolean
    dynamic?: 'resource-action'
  } = {},
): NonNullable<Definition['abilities']> {
  return (g, p, side, phase) => {
    if (phase !== 'action' || side !== p.owner || g[side].clicks <= 0 || (allowed && !allowed(g, p))) return []
    const offer = abilityOffer(typeof label === 'function' ? label(g, p) : label, 1)
    const verb = badge ?? offer.terms?.effect ?? offer.labelMessage
    return [{
      kind: 'ability',
      ...offer,
      pickVerb: english(verb), pickVerbMessage: verb,
      ...(!additionalCost && { singleClick: true as const }),
      ...(dynamic && { dynamic }),
      ...(effect.runTargets && { runTargets: effect.runTargets(g, 1) }),
      exec: function* () {
        g.spendClicks(side, 1, p)
        if (markUsed) p.marks.used = g.serial
        yield* effect(g, p)
      },
    }]
  }
}
