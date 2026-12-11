import { clicks } from './logMessages.ts'
import { creditMessage, labeled, msg, named, type Message } from './messages.ts'

// Only information visible before accepting the offer belongs here. The
// canonical label and private choice value remain independent of these terms.
export type ActionTerms = {
  effect: Message
  cost?: Message
  detail?: Message
  cue?: 'credits' | 'return' | 'tag' | 'draw' | 'charge' | 'trash' | 'remove' | 'run' | 'host' | 'install' | 'weaken' | 'move'
  creditGain?: true
}

export const combinedCost = (first: Message, second: Message) => named('{first} + {second}', { first, second })
export const clickAmount = (n: number) => msg('{0}[click]', n)
export const gainCredits = (amount: number): ActionTerms => ({ effect: msg('Gain {0}₡', amount), creditGain: true })

export function describe(label: string | Message, terms: ActionTerms) {
  return { ...labeled(typeof label === 'string' ? msg(label) : label), terms }
}

// A toll is the option itself. Keep it on one line with the printed symbol.
export function payCredits(amount: number) {
  return describe(msg('Pay {0}', creditMessage(amount)), { effect: msg('Pay {0}₡', amount) })
}

export function spendClicks(amount: number) {
  return { clickCost: amount, ...describe(msg('Spend {0}', clicks(amount)), { effect: msg('Spend {0}', clickAmount(amount)) }) }
}

// Render the same clauses on surfaces that have room for only one label.
// Named slots let a translation reorder the whole cost or consequence.
export function termsOffer(terms: ActionTerms) {
  const { cost, detail } = terms
  const effect = detail ? named('{effect} · {detail}', { effect: terms.effect, detail }) : terms.effect
  return describe(cost ? named('{cost} · {effect}', { cost, effect }) : effect, terms)
}

type AbilityTerms = ActionTerms & { regainClicks?: true }
export type OfferLabel = string | Message | AbilityTerms | ReturnType<typeof describe>

function withClicks(terms: AbilityTerms, clicks: number): ActionTerms {
  if (!clicks) return terms
  const { regainClicks, cost, ...rest } = terms
  const spend = msg(regainClicks ? 'Spend and regain {0}' : 'Spend {0}', clickAmount(clicks))
  return { ...rest, cost: cost ? combinedCost(spend, cost) : spend }
}

// The same click count gates the offer, pays for it and prices it on the board.
export function abilityOffer(label: OfferLabel, clicks: number) {
  if (typeof label === 'string') label = msg(label)
  if ('effect' in label) return termsOffer(withClicks(label, clicks))
  if ('terms' in label) return { ...label, terms: withClicks(label.terms, clicks) }
  return clicks ? describe(label, withClicks({ effect: label }, clicks)) : labeled(label)
}
