import { creditMessage, joinMessages, labeled, msg, type Message } from './messages.ts'

// Only information visible before accepting the offer belongs here. The
// canonical label and private choice value remain independent of these terms.
export type ActionTerms = {
  effect: Message
  cost?: Message
  detail?: Message
  cue?: 'credits' | 'return' | 'tag' | 'draw' | 'charge' | 'trash' | 'remove' | 'run' | 'host' | 'install' | 'weaken' | 'move'
  creditGain?: true
}

export const clickAmount = (n: number) => msg('{0}', n + '[click]')
export const gainCredits = (amount: number): ActionTerms => ({ effect: msg('Gain {0}₡', amount), creditGain: true })

export function describe(label: string | Message, terms: ActionTerms & { regainClicks?: true }) {
  return { ...labeled(typeof label === 'string' ? msg(label) : label), terms }
}

// A toll is the option itself. Keep it on one line with the printed symbol.
export function payCredits(amount: number, label = msg('Pay {0}', creditMessage(amount))) {
  return describe(label, { effect: msg('Pay {0}₡', amount) })
}

export type OfferLabel = string | Message | ReturnType<typeof describe>

// The same click count gates the offer, pays for it and prices it on the board.
export function abilityOffer(label: OfferLabel, clicks: number) {
  if (typeof label === 'string') return labeled(msg(label))
  if (!('terms' in label)) return labeled(label)
  if (!clicks) return label
  const { regainClicks, ...terms } = label.terms
  const spend = msg(regainClicks ? 'Spend and regain {0}' : 'Spend {0}', clickAmount(clicks))
  terms.cost = terms.cost ? joinMessages([spend, terms.cost], ' + ') : spend
  return { ...label, terms }
}
