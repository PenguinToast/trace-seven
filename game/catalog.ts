import cardData from './data/cards.json' with { type: 'json' }
import deckData from './data/decks.json' with { type: 'json' }
import restrictionData from './data/banLists.json' with { type: 'json' }
import { heistCards } from './heist/physical.ts'
import { mediaUrl } from './mediaUrl.ts'
import type { Side } from './types.ts'

export type Card = {
  replayOnly?: true
  id: string
  code: string
  title: string
  text: string
  art: string
  faces: { title: string; text: string; art: string }[]
  designer: string
  artist: string
  type: string
  side: Side
  subtypes: string[]
  set: string
  faction: string
  formats: string[]
  cost: number | null
  strength: number | null
  link: number
  memory: number | null
  trash: number | null
  advancement: number | null
  points: number | null
  unique: boolean
  copies: number
  minSize: number
  limit: number | null
  influence: number | null
}
export type Deck = {
  name: string
  identity: string
  side: Side
  cards: Record<string, number>
  format: string
  plan?: string
}

export const decks: Record<string, Deck> = Object.assign(Object.create(null), deckData)
export const formats: Record<string, string> = {
  starter: 'First game',
  boosted: 'Boosted starter',
  system_gateway: 'System Gateway',
  core: 'Gateway + Elevation',
  startup: 'Startup',
  standard: 'Standard',
  open: 'Open NSG',
}
export const fixedList = (format: string) => format === 'starter' || format === 'boosted'

type BanList = (typeof restrictionData)[keyof typeof restrictionData] & { restrictions: string[] }
export const banLists: Partial<Record<string, BanList>> = Object.create(null)
const bans: Partial<Record<string, Set<string>>> = Object.create(null)
for (const [format, list] of Object.entries(restrictionData)) {
  const cap = list.maxBigAgendas
  banLists[format] = {
    ...list,
    restrictions: cap === null
      ? []
      : [`${formats[format]} allows at most ${cap} agendas worth 3 or more printed points. Count every copy.`],
  }
  bans[format] = new Set(list.banned)
}

// The raw catalog records pool membership across printings. Expose only legal
// formats on the live card, preserving the catalog used by existing recordings.
export const cards: Record<string, Card> = Object.create(null)
for (const card of cardData) {
  cards[card.id] = {
    ...(card as Card),
    formats: card.formats.filter((format) => !bans[format]?.has(card.id)),
  }
}

// Lookup includes scenario pieces. Enumeration is deliberately restricted
// to printed NSG cards (deckbuilding, name-a-card effects and art staging).
for (const card of heistCards) {
  const art = mediaUrl(card.art)
  Object.defineProperty(cards, card.id, { value: art === card.art ? card : { ...card, art } })
}

// A historical ID is permanent. If the catalog merges printings, point
// the old ID at the surviving display card. If a print retires completely,
// move its display record here. Neither case registers executable rules.
type HistoricalPrint = string | Omit<Card, 'id' | 'formats' | 'copies'>
const historical: Record<string, HistoricalPrint> = {}

export function registerHistoricalPrint(catalog: Record<string, Card>, id: string, print: HistoricalPrint) {
  const display = typeof print === 'string' ? catalog[print] : print
  if (Object.hasOwn(catalog, id) || !display || display.replayOnly)
    throw Error('Invalid historical printing ' + id)
  // Replays retain the old ID in references and captions. Enumeration
  // stays limited to playable cards, including for name-a-card abilities.
  const value: Card = { ...display, id, replayOnly: true, formats: [], copies: 0 }
  Object.defineProperty(catalog, id, { value, configurable: true })
}
for (const [id, print] of Object.entries(historical)) registerHistoricalPrint(cards, id, print)

export function cardLegality(card: Card, format: string): 'legal' | 'banned' | 'outside' {
  if (bans[format]?.has(card.id)) return 'banned'
  return card.formats.includes(format) ? 'legal' : 'outside'
}

const ampere = 'ampere_cybernetics_for_anyone'
const nova = 'nova_initiumia_catalyst_impetus'

export function copyLimit(identity: Card, card: Card) {
  return identity.id === ampere || identity.id === nova ? 1 : card.copies
}

export function factionLocked(identity: Card, card: Card) {
  return card.faction !== identity.faction && card.influence === null &&
    !(identity.id === ampere && card.type === 'agenda')
}

export function deckStats(deck: Deck) {
  const id = cards[deck.identity]
  let size = 0,
    influence = 0,
    points = 0
  for (const [key, n] of Object.entries(deck.cards)) {
    const card = cards[key]
    if (!card || !Number.isSafeInteger(n) || n < 1) continue
    size += n
    points += (card.points ?? 0) * n
    if (card.faction !== id?.faction) influence += n * (card.influence ?? 0)
  }
  const minimum = id?.minSize ?? 40
  // A constructed Corp needs 18–19 at 40–44, then two more per five cards (CR 1.4.6).
  const required =
    deck.side === 'runner'
      ? 0
      : fixedList(deck.format)
      ? deck.format === 'starter'
        ? 14
        : 18
      : 2 * Math.floor(Math.max(size, minimum, 40) / 5) + 2
  return { size, influence, points, minimum, limit: id?.limit ?? null, required }
}

export function validate(deck: Deck): string[] {
  if (!deck || typeof deck.name !== 'string' || !deck.name.trim() || deck.name.length > 120)
    return ['Give the deck a name of 1 to 120 characters.']
  if (typeof deck.format !== 'string' || !Object.hasOwn(formats, deck.format))
    return ['Choose a known format.']
  if (deck.side !== 'runner' && deck.side !== 'corp') return ['Choose Runner or Corp.']
  if (
    typeof deck.identity !== 'string' ||
    cards[deck.identity]?.type !== 'identity' ||
    cards[deck.identity].side !== deck.side
  )
    return ['Choose an identity for your side.']
  if (!deck.cards || typeof deck.cards !== 'object' || Array.isArray(deck.cards))
    return ['Submit a list of card quantities.']

  const { format, side } = deck
  const id = cards[deck.identity]
  const entries = Object.entries(deck.cards)
  if (fixedList(format)) {
    const template = decks[format + '-' + side]
    return template.identity === id.id &&
      entries.length === Object.keys(template.cards).length &&
      entries.every(([k, n]) => Object.hasOwn(template.cards, k) && template.cards[k] === n)
      ? []
      : [
          'Starter games require the exact NSG list. To customize it, choose System Gateway and a faction identity.',
        ]
  }

  const errors: string[] = []
  const list = banLists[format]
  function checkCard(c: Card) {
    const status = cardLegality(c, format)
    if (status === 'banned') errors.push(`${c.title} is banned by ${list!.name}.`)
    if (status === 'outside') errors.push(`${c.title} is ineligible for ${formats[format]}.`)
  }
  checkCard(id)
  let big = 0
  const factionAgendas = new Map<string, number>()
  for (const [key, n] of entries) {
    const c = cards[key]
    if (!c) {
      errors.push(`Unknown card ${key}.`)
      continue
    }
    if (c.type === 'identity' || c.side !== side) errors.push(`Remove ${c.title} from your ${side} deck.`)
    checkCard(c)
    const cap = copyLimit(id, c)
    if (!Number.isSafeInteger(n) || n < 1 || n > cap)
      errors.push(`${c.title} requires a whole quantity of 1 to ${cap}, or remove it.`)
    if (c.type === 'agenda' && (c.points ?? 0) >= 3) big += n
    if (c.faction !== id.faction && c.influence === null) {
      if (factionLocked(id, c)) errors.push(`${c.title} is faction-only.`)
      else factionAgendas.set(c.faction, (factionAgendas.get(c.faction) ?? 0) + 1)
    }
  }
  for (const [faction, count] of factionAgendas)
    if (count > 2) errors.push(`Ampère allows only two different ${faction.replaceAll('_', ' ')} agendas.`)
  if (side === 'corp' && list?.maxBigAgendas != null && big > list.maxBigAgendas)
    errors.push(`${list.restrictions[0]} You have ${big}.`)
  const { size, minimum, limit, influence, required, points } = deckStats(deck)
  if (size < minimum) errors.push(`Add ${minimum - size} more cards to reach ${minimum}.`)
  if (limit !== null && influence > limit)
    errors.push(`Cut ${influence - limit} influence to stay within ${limit}.`)
  if (side === 'corp' && (points < required || points > required + 1))
    errors.push(`Include ${required} or ${required + 1} agenda points. You have ${points}.`)
  return errors
}
