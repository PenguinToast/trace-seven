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
  return display(label, clicks, raw => abilityOffer(raw, clicks, payment))
}

// Inspect the actual public or private quote before it is combined with
// the click payment. Evaluate it only once, just like an ordinary offer.
export function clickDisplay(label: AbilityLabel, additionalCost?: boolean) {
  return display(label, 1, raw => {
    const terms = 'terms' in raw ? raw.terms : 'effect' in raw ? raw : undefined
    const offer = abilityOffer(raw, 1)
    // A separate, unquoted cost invalidates even a partial board price.
    if (additionalCost && offer.terms?.boardPrice) delete offer.terms.boardPrice
    return {
      ...offer,
      ...(!additionalCost && !terms?.cost && !terms?.boardPrice && { singleClick: true as const }),
    }
  })
}

function display<T extends ReturnType<typeof abilityOffer>>(label: AbilityLabel, clicks: number, read: (raw: OfferLabel) => T) {
  const fixed = (printed: OfferLabel) => {
    const offer = read(printed)
    const terms = termsOf(offer)
    // Only static, structured effects identify a click action in turn history.
    const history = clicks && ('terms' in printed || 'effect' in printed)
      ? { label: terms.effect, help: [terms.cost, terms.detail].filter(line => line !== undefined) }
      : {}
    return { offer, terms, history }
  }
  if ('publicQuote' in label) {
    const offer = (g: Game, p: Piece) => read(label.publicQuote(g, p))
    const publicTerms = (g: Game, p: Piece) => termsOf(offer(g, p))
    const history = label.printed && fixed(label.printed).history
    return { offer, action: { clicks, publicTerms, ...history } }
  }
  if ('quote' in label) {
    const offer = (g: Game, p: Piece) => read(label.quote(g, p))
    const { terms, history } = fixed(label.printed)
    return { offer, action: { clicks, terms, ...history } }
  }
  const { offer, terms, history } = fixed(label)
  return { offer: () => offer, action: { clicks, terms, ...history } }
}
