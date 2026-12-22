import type { Option } from './api.ts'
import { nativeActions } from './native.ts'
import { nativeShortcut } from './nativeActions.ts'
import { clicks, counter } from './logMessages.ts'
import type { CounterCost, DamageType } from '../types.ts'
import { creditMessage, joinMessages, labeled, msg, named, opaque, type Message } from './messages.ts'

// A bit in the mask places that instruction in A. Keep printed order in both groups.
export function splitGroups(effects: Message[], mask: number) {
  return ['A', 'B'].map((group, index) => joinMessages([
    msg('{0}', opaque(group)),
    joinMessages(effects.filter((_, i) => Boolean(mask & (1 << i)) === (index === 0))),
  ], ' — '))
}

// The complete, public payment for a deliberate tap on an installed card.
// Payment eligibility and execution still belong to its printed rule.
export type BoardPrice = {
  clicks?: number
  credits?: number | 'X'
  counter?: CounterCost
  trash?: true
  remove?: 'self' | 'program'
  forfeit?: true
  grip?: number
}

// Only information visible before accepting the offer belongs here. The
// canonical label and private choice value remain independent of these terms.
export type ActionTerms = {
  effect: Message
  cost?: Message
  boardPrice?: BoardPrice
  detail?: Message
  cue?: 'credits' | 'return' | 'tag' | 'draw' | 'charge' | 'trash' | 'remove' | 'run' | 'host' | 'install' | 'weaken' | 'move'
  creditGain?: true
  // A counter this ability adds to its own source, even on the first use.
  stores?: import('../cardCounters.ts').CardCounter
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

// Produce both payment representations from the same numbers. Extra costs
// without a complete board price keep the ability in the review panel.
const priced = (cost: Message, boardPrice: Omit<BoardPrice, 'clicks'>) => ({ cost, boardPrice })
const trash = msg('Trash this card')
export const boardCosts = {
  trash: priced(trash, { trash: true }),
  removeSelf: priced(msg('Remove from game'), { remove: 'self' }),
  removeProgram: priced(msg('Remove an installed program from the game'), { remove: 'program' }),
  forfeit: priced(msg('Forfeit an agenda'), { forfeit: true }),
  rez: priced(msg('Pay the ice’s printed rez cost'), { credits: 'X' }),
  credits: (credits: number) => priced(msg('{0}₡', credits), { credits }),
  counter: (count: number, type: CounterCost['type']) => priced(counter(count, type), { counter: { count, type } }),
  trashAndCredits: (credits: number) => priced(combinedCost(msg('Pay {0}₡', credits), trash), { trash: true, credits }),
  trashAndCounter: (count: number, type: CounterCost['type']) =>
    priced(joinMessages([trash, counter(count, type)]), { trash: true, counter: { count, type } }),
  trashAndGrip: priced(joinMessages([trash, msg('Trash a card from the grip')]), { trash: true, grip: 1 }),
}

export const clickAmount = (n: number) => msg('{0}[click]', n)
export const additionalCost = (amount: Message) => msg('Additional cost · {0}', amount)
export const signedCost = (label: Message, amount: Message, sign: string) => joinMessages([label, amount], ' ' + sign)
export function paymentAmount(clicks: number, credits = 0) {
  const money = msg('{0}₡', credits)
  if (!clicks) return money
  return credits ? combinedCost(clickAmount(clicks), money) : clickAmount(clicks)
}
export const gainCredits = (amount: number): ActionTerms => ({ effect: msg('Gain {0}₡', amount), creditGain: true })
export const trashOneBadge = (pile: Message) => joinMessages([pile, msg('{0}', opaque('−1'))], ' ')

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
  const { regainClicks, boardPrice, ...rest } = terms
  const result: ActionTerms = rest
  // An extra unquoted payment or a refund invalidates a board shortcut.
  if (boardPrice && terms.cost && !payment && !regainClicks)
    result.boardPrice = clicks ? { ...boardPrice, clicks } : boardPrice
  if (payment) result.cost = result.cost ? combinedCost(payment, result.cost) : payment
  if (clicks) {
    const spend = msg(regainClicks ? 'Spend and regain {0}' : 'Spend {0}', clickAmount(clicks))
    result.cost = result.cost ? combinedCost(spend, result.cost) : spend
  }
  return result
}

// A complete price authorizes a deliberate tap, never a repeat. Explicit
// printed shortcuts carry their own limits and mode-specific behavior.
export function boardShortcut(o: Option, count: number, granted: boolean, shared: boolean, printed: boolean) {
  if (nativeActions) return nativeShortcut(o, count, granted, shared, printed)
  if (granted || shared) return
  if (printed) return 'printed'
  if (o.terms?.boardPrice && o.kind === 'ability' && count === 1 && !o.playWarning &&
      o.abilityMode === undefined && o.abilityOrder === undefined) return 'single'
}

export function abilityOffer(label: OfferLabel, clicks: number, payment?: Message): ReturnType<typeof labeled> & { terms?: ActionTerms } {
  if ('effect' in label) return termsOffer(withPayment(label, clicks, payment))
  if ('terms' in label) return { ...label, terms: withPayment(label.terms, clicks, payment) }
  return clicks || payment ? describe(label, withPayment({ effect: label }, clicks, payment)) : labeled(label)
}
