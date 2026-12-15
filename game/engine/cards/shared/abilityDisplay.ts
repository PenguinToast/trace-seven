import { abilityOffer, type ActionTerms, type OfferLabel } from '../../actionTerms.ts'
import type { Game, Piece } from '../../api.ts'
import type { Message } from '../../messages.ts'

type Quote = (g: Game, p: Piece) => OfferLabel

// A live quote may depend on targets, hidden cards or a particular phase.
// Only a public quote can also be evaluated when the ability is blocked.
export const previewTerms = (printed: ActionTerms, quote: Quote) => ({ printed, quote })
export const publicQuote = (quote: Quote, printed?: ActionTerms) => ({ printed, publicQuote: quote })
export type AbilityLabel = OfferLabel | ReturnType<typeof previewTerms> | ReturnType<typeof publicQuote>

const termsOf = (offer: ReturnType<typeof abilityOffer>) => offer.terms ?? { effect: offer.labelMessage }

export function abilityDisplay(label: AbilityLabel, clicks: number, payment?: Message) {
  const read = (display: OfferLabel) => abilityOffer(display, clicks, payment)
  const fixed = (printed: OfferLabel) => {
    const offer = read(printed)
    const terms = termsOf(offer)
    // Only static, structured effects identify a click action in turn history.
    const history = clicks && typeof printed !== 'string' && ('terms' in printed || 'effect' in printed)
      ? { label: terms.effect, help: [terms.cost, terms.detail].filter(line => line !== undefined) }
      : {}
    return { offer, terms, history }
  }
  if (typeof label !== 'string' && 'publicQuote' in label) {
    const offer = (g: Game, p: Piece) => read(label.publicQuote(g, p))
    const publicTerms = (g: Game, p: Piece) => termsOf(offer(g, p))
    const history = label.printed && fixed(label.printed).history
    return { offer, action: { clicks, publicTerms, ...history } }
  }
  if (typeof label !== 'string' && 'quote' in label) {
    const offer = (g: Game, p: Piece) => read(label.quote(g, p))
    const { terms, history } = fixed(label.printed)
    return { offer, action: { clicks, terms, ...history } }
  }
  const { offer, terms, history } = fixed(label)
  return { offer: () => offer, action: { clicks, terms, ...history } }
}
