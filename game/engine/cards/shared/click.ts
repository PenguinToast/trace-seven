import { english, type Message } from '../../messages.ts'
import { abilityOffer, type ActionTerms, type OfferLabel } from '../../actionTerms.ts'
import { activated, type Requirement } from '../../activated.ts'
import type { Definition, Effect, Game, Piece } from '../../api.ts'

type Preview = ((g: Game, p: Piece) => OfferLabel) & { printedTerms?: ActionTerms; publicQuote?: boolean }
export type ClickLabel = OfferLabel | Preview

// Use the printed terms when a live quote depends on a target or balance.
export const previewTerms = (printedTerms: ActionTerms, quote: Preview, { publicQuote = false } = {}) =>
  Object.assign(quote, { printedTerms, publicQuote })

export function printedAction(label: ClickLabel, clicks: number, payment?: Message) {
  const read = (display: OfferLabel) => {
    const offer = abilityOffer(display, clicks, payment)
    return offer.terms ?? { effect: offer.labelMessage }
  }
  // Bare functions show public values such as counters. A target-dependent
  // quote supplies separate printedTerms, so it only runs for a legal offer.
  const printed = typeof label === 'function' ? label.printedTerms : label
  const fixed = printed === undefined ? undefined : read(printed)
  const terms = typeof label === 'function' && (!fixed || label.publicQuote)
    ? (g: Game, p: Piece) => read(label(g, p))
    : fixed!
  // Only static, structured effects identify a click action in turn history.
  if (!fixed || !printed || typeof printed === 'string' || !('terms' in printed || 'effect' in printed))
    return { clicks, terms }
  return { clicks, terms, label: fixed.effect, help: [fixed.cost, fixed.detail].filter(line => line !== undefined) }
}

// Only a sole click cost can be paid directly from the board. An ability
// with an extra cost or another mode still spends a click in the same way.
export function click(
  label: ClickLabel, badge: Message | undefined, effect: Effect, need?: Requirement,
  { markUsed, additionalCost, dynamic }: {
    markUsed?: boolean
    additionalCost?: boolean
    dynamic?: 'resource-action'
  } = {},
): NonNullable<Definition['abilities']> {
  return activated({ ...printedAction(label, 1), need }, (g, p, side) => {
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
  })
}
