import { clicks } from './logMessages.ts'
import type { DamageType } from '../types.ts'
import { creditMessage, joinMessages, labeled, msg, named, opaque, type Message } from './messages.ts'

// A bit in the mask places that instruction in A. Keep printed order in both groups.
export function splitGroups(effects: Message[], mask: number) {
  return ['A', 'B'].map((group, index) => joinMessages([
    msg('{0}', opaque(group)),
    joinMessages(effects.filter((_, i) => Boolean(mask & (1 << i)) === (index === 0))),
  ], ' — '))
}

// Only information visible before accepting the offer belongs here. The
// canonical label and private choice value remain independent of these terms.
export type ActionTerms = {
  effect: Message
  cost?: Message
  detail?: Message
  cue?: 'credits' | 'return' | 'tag' | 'draw' | 'charge' | 'trash' | 'remove' | 'run' | 'host' | 'install' | 'weaken' | 'move'
  creditGain?: true
  // Some printed options avoid the whole hit before the damage window opens.
  prevention?: { amount: number; avoids?: DamageType; gain?: Message }
}

export function preventDamage(amount: number,
  exchange: ({ cost: Message; gain?: never } | { gain: Message; cost?: never }) &
    { detail?: Message; avoids?: DamageType }): ActionTerms {
  const { gain, avoids, ...price } = exchange
  return { effect: msg('Prevent {0}', amount), ...price,
    prevention: { amount, ...(avoids && { avoids }), ...(gain && { gain }) } }
}

export const combinedCost = (first: Message, second: Message) => named('{first} + {second}', { first, second })
export const clickAmount = (n: number) => msg('{0}[click]', n)
export const additionalCost = (amount: Message) => msg('Additional cost · {0}', amount)
export const signedCost = (label: Message, amount: Message, sign: string) => joinMessages([label, amount], ' ' + sign)
export function paymentAmount(clicks: number, credits = 0) {
  const money = msg('{0}₡', credits)
  if (!clicks) return money
  return credits ? combinedCost(clickAmount(clicks), money) : clickAmount(clicks)
}
export const gainCredits = (amount: number): ActionTerms => ({ effect: msg('Gain {0}₡', amount), creditGain: true })

export const basicSources = {
  credit: 'Gain credit', 'remove-tag': 'Remove tag', advance: 'Advance', 'trash-resource': 'Trash resource', run: 'Run',
}

const basicEffects = {
  play: msg('Play'), install: msg('Install'), advance: msg('Advance'), rez: msg('Rez'), score: msg('Score'),
}

// Both actionable and disabled controls use the same verb and price format.
export function basicTerms(kind: keyof typeof basicEffects, creditCost?: number | null, clickCost = 1): ActionTerms {
  const credits = creditCost === undefined ? undefined : msg('{0}₡', creditCost ?? 'X')
  const clicks = kind === 'rez' || kind === 'score' ? undefined : clickAmount(clickCost)
  return { effect: basicEffects[kind], cost: clicks && credits ? joinMessages([clicks, credits], ' + ') : clicks ?? credits }
}

export const trashResourceCredits = 2
export const trashResourceMessage = (amount = trashResourceCredits) => named('Corp spends {clicks} and {credits} to trash a resource',
  { clicks: clicks(1), credits: creditMessage(amount) })
export const trashResourcePayment = trashResourceMessage()
export const hqRequirement = (n: number, source: Message) => named('{n} from HQ required by {source}', { n, source })
export const trashFromHQ = (count: number) => msg('Trash {0} from HQ', count)
export function trashResourceTerms(hq = 0, credits: number | null = trashResourceCredits, clicks = 1): ActionTerms {
  const cost = combinedCost(clickAmount(clicks), msg('{0}₡', credits ?? 'X'))
  return { effect: msg('Trash'), cost: hq ? combinedCost(trashFromHQ(hq), cost) : cost }
}

export const chooseInstallDestination = msg('Choose where to install')

export function installTerms(price?: number | null, chooseHost = false, clicks = 1): ActionTerms {
  return chooseHost
    ? { ...basicTerms('install', undefined, clicks), detail: chooseInstallDestination }
    : basicTerms('install', price, clicks)
}

export function describe(label: Message, terms: ActionTerms) {
  return { ...labeled(label), terms }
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
export type OfferLabel = Message | AbilityTerms | ReturnType<typeof describe>

// Builders pass the costs they charge. A card supplies only its additional costs.
function withPayment(terms: AbilityTerms, clicks: number, payment?: Message): ActionTerms {
  const { regainClicks, ...result } = terms
  if (payment) result.cost = result.cost ? combinedCost(payment, result.cost) : payment
  if (clicks) {
    const spend = msg(regainClicks ? 'Spend and regain {0}' : 'Spend {0}', clickAmount(clicks))
    result.cost = result.cost ? combinedCost(spend, result.cost) : spend
  }
  return result
}

export function abilityOffer(label: OfferLabel, clicks: number, payment?: Message): ReturnType<typeof labeled> & { terms?: ActionTerms } {
  if ('effect' in label) return termsOffer(withPayment(label, clicks, payment))
  if ('terms' in label) return { ...label, terms: withPayment(label.terms, clicks, payment) }
  return clicks || payment ? describe(label, withPayment({ effect: label }, clicks, payment)) : labeled(label)
}
