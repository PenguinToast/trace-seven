import { catalogKey, opaque, english, msg, named, type Message } from './engine/messageFormat.ts'
import cardData from './data/cards.json' with { type: 'json' }
import historicalCards from './data/historicalCards.json' with { type: 'json' }
import historicalRules from './data/historicalRules.json' with { type: 'json' }
import rebootCards from './data/rebootCards.json' with { type: 'json' }
import rebootPools from './data/rebootPools.json' with { type: 'json' }
import { baseDesign } from './reboot.ts'
import setIndex from './data/setIndex.json' with { type: 'json' }
import deckData from './data/decks.json' with { type: 'json' }
import restrictionData from './data/banLists.json' with { type: 'json' }
import { formerSystemTitles, heistCards } from './heist/physical.ts'
import { mediaUrl } from './mediaUrl.ts'
import { historyPools, historyList, inHistoryPool, type HistoryList, type HistoryPool } from './formatHistory.ts'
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
  collaboration?: string[] | null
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
// Keep the set of labels finite even for a runtime format or faction ID.
function labelsById<Label extends string>(labels: Record<string, Label>) { return labels }

export const formats = labelsById({
  starter: 'First game',
  boosted: 'Boosted starter',
  system_gateway: 'System Gateway',
  core: 'Gateway + Elevation',
  startup: 'Startup',
  standard: 'Standard',
  open: 'Open NSG',
  unlimited: 'Unlimited',
})
export const familyName = (id: string) =>
  id === 'eternal' ? 'Eternal' : id === 'reboot' ? 'Reboot' : formats[id]
export const fixedList = (format: string) => format === 'starter' || format === 'boosted'

// Legacy IDs are edition pins. Never replace these with a moving "latest" rule.
// A new edition gets a different ID in profiles, room settings and saved games.
export function formatId(pool: HistoryPool, listId: string) {
  if (pool.id === 'standard-vantage_point') {
    if (listId === 'standard_balance_update_26_08') return 'standard'
    if (!listId) return 'open'
  }
  if (pool.id === 'startup-vantage_point' && listId === 'startup_balance_update_26_09') return 'startup'
  if (pool.id === 'eternal-vantage_point' && !listId) return 'unlimited'
  return 'history:' + pool.id + ':' + listId
}

type FormatSpec = { pool: HistoryPool; list?: HistoryList }
// Store just the supported pairings, never a second copy of the card catalog.
const editions = new Map<string, FormatSpec>()
for (const pool of historyPools) {
  editions.set(formatId(pool, ''), { pool })
  for (const id of pool.lists) {
    if (!id) continue
    const list = historyList(id)
    if (!list || list.family !== pool.family) throw Error('Invalid list for ' + pool.id + ': ' + id)
    editions.set(formatId(pool, id), { pool, list })
  }
}
export const formatSpec = (id: string) => editions.get(id)
// An empty list is a rules choice in NSG formats. In Reboot the pool
// alone identifies the edition.
export const usesLists = (pool: HistoryPool) => pool.family !== 'reboot'
export const knownFormat = (id: string) => Object.hasOwn(formats, id) || editions.has(id)
export const historicalFormat = (id: string) => editions.has(id) && !Object.hasOwn(formats, id)

export function listName(list?: HistoryList) {
  if (!list) return msg('No list')
  const label = list.kind === 'mwl' ? 'MWL ' + list.version
    : list.kind === 'sunset' ? 'Sunset ' + list.version : list.version
  return msg('{0}', opaque(label))
}

export function formatName(id: string) {
  const spec = formatSpec(id)
  if (Object.hasOwn(formats, id) && (!spec || spec.list)) return msg(formats[id])
  if (!spec) return msg('Choose a known format.')
  const { pool, list } = spec
  const family = msg(familyName(pool.family))
  if (!usesLists(pool)) return msg('{0} · {1}', family, msg(catalogKey(pool.name)))
  return msg('{0} · {1} · {2}', family, msg(catalogKey(pool.name)), listName(list))
}

export const factions = labelsById({
  anarch: 'Anarch',
  criminal: 'Criminal',
  shaper: 'Shaper',
  haas_bioroid: 'Haas-Bioroid',
  jinteki: 'Jinteki',
  nbn: 'NBN',
  weyland_consortium: 'Weyland',
})

type BanList = (typeof restrictionData)[keyof typeof restrictionData] & { heading: Message; restrictions: Message[] }
export const banLists: Partial<Record<string, BanList>> = Object.create(null)
const bans: Partial<Record<string, Set<string>>> = Object.create(null)
for (const [format, list] of Object.entries(restrictionData)) {
  const cap = list.maxBigAgendas
  const version = list.name.lastIndexOf(' ')
  banLists[format] = {
    ...list,
    heading: msg('{0} {1}', msg(catalogKey(list.name.slice(0, version))), opaque(list.name.slice(version + 1))),
    restrictions: cap === null
      ? []
      : [msg('{0} allows at most {1} agendas worth 3 or more printed points. Count every copy.', msg(formats[format]), cap)],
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

// The workshop also indexes unimplemented designs. They never enter the
// engine catalog, even via puzzle setup, import or name-a-card effects.
export const workshopCards: Record<string, Card> = Object.assign(Object.create(null), cards)
export const historicalIds = new Set<string>(historicalCards.map(c => c.id))
export const rebootIds = new Set<string>(rebootCards.map(c => c.id))
// Generated printings share the deferred rules and localized art pipeline.
export const generatedIds = new Set([...historicalIds, ...rebootIds])
export const setNames: Record<string, string> = { ...rebootPools.names, ...setIndex.names }
const reprints: Record<string, string[]> = Object.assign(Object.create(null), setIndex.reprints)
export const cardSets = (card: Card) => reprints[card.id] ?? [card.set]
for (const card of Object.values(cards)) if (card.formats.includes('open')) card.formats.push('unlimited')
for (const c of historicalCards) workshopCards[c.id] = c as Card
// Keep excluded designs available to inspect. Some still have executable
// rules for compatibility with saved scenarios, but no playable format.
const specialProducts = new Set(['terminal_directive_campaign', 'draft', 'napd_multiplayer'])
for (const id of historicalRules as string[]) {
  if (!historicalIds.has(id) || cards[id]) throw Error('Invalid historical card: ' + id)
  cards[id] = workshopCards[id] = { ...workshopCards[id], formats: specialProducts.has(workshopCards[id].set) ? [] : ['unlimited'] }
}

// Rebalanced designs have independent IDs. Unchanged cards share their
// original records. Reverse sides and created cards cannot go in a deck.
const rebootEditions = historyPools.filter(pool => pool.family === 'reboot')
for (const c of rebootCards) {
  if (workshopCards[c.id]) throw Error('Duplicate Reboot design: ' + c.id)
  const formats = rebootEditions.filter(pool => inHistoryPool(pool.id, c.id)).map(pool => formatId(pool, ''))
  cards[c.id] = workshopCards[c.id] = { ...c as Card, formats }
}
// Include unchanged booster reprints when filtering by set. They use the
// original printing and do not change any archived NSG pool membership.
for (const [set, ids] of Object.entries(rebootPools.sets)) {
  if (!set.startsWith('reboot_')) continue
  for (const id of ids)
    if (!rebootIds.has(id)) reprints[id] = [...cardSets(cards[id]), set]
}

// Starter identities belong to fixed lists and don't carry format tags.
export const catalogOnly = (c: Card) => generatedIds.has(c.id) && !c.formats.length

// Lookup includes scenario pieces. Enumeration is deliberately restricted
// to playable cards (deckbuilding, name-a-card effects and art staging).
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

export type CardTitle = { title: string; id: string; face?: number }
type ActiveCard = { card: Card; marks: Record<string, number> }
export type NamedCard = CardTitle | ActiveCard
export function printedFace(card: Card, face?: number): CardTitle {
  const reverse = face && card.faces[face - 1]
  return reverse ? { id: card.id, title: reverse.title, face } : card
}
export const activePrint = (piece: ActiveCard) => printedFace(piece.card, piece.marks.face)

// Historical titles and deliberately abbreviated names have no design.
export const cardAlias = (text: string): Message => msg('@card', text)

// Keep explicit IDs for current system forms and for constructed cards
// whose titles can still mean a system in a resumed game.
const sharedTitles = new Set([...heistCards.map(c => c.title), ...formerSystemTitles.values()])
export const requiresCardId = (title: string) => sharedTitles.has(title)
export function cardName(card: NamedCard): Message {
  const { title, id, face } = 'card' in card ? activePrint(card) : card
  if (!requiresCardId(title)) return msg('@card', title)
  const message = named('@card', { 0: title, id, ...(face && { face }) })
  if (!cardReference(message)) throw Error('Invalid public card reference')
  return message
}

// Accept only a catalog design and face matching the title already
// disclosed to this viewer. A private instance handle is never a design.
export function cardReference(message: Message) {
  const args = message.args
  if (message.key !== '@card' || !args || typeof args.id !== 'string' || typeof args[0] !== 'string') return
  const { id, face } = args
  const card = cards[id]
  if (!card || (face !== undefined && (typeof face !== 'number' || !Number.isInteger(face) || face < 0))) return
  const print = face ? card.faces[face - 1] : card
  if (print && (print.title === args[0] || (!face && formerSystemTitles.get(id) === args[0])))
    return { id, text: print.title, ...(face && { face }) }
}

// One restricted design, including the identity, may be used up to its
// normal copy limit. Eternal points buy a whole playset. MWL influence
// adjustments instead apply per copy, even in faction or on a free import.
const restrictedRule = msg('Choose at most one restricted title, including your identity.')
const pointsRule = (limit: number) => msg('Spend at most {0} list points. Count each title once.', limit)
const agendaRule = (format: string, limit: number) => msg(
  '{0} allows at most {1} agendas worth 3 or more printed points. Count every copy.', formatName(format), limit)

export function formatRestrictions(format: string): Message[] {
  if (banLists[format]) return banLists[format]!.restrictions
  const list = formatSpec(format)?.list
  if (!list) return []
  const out: Message[] = []
  if (list.maxBigAgendas != null) out.push(agendaRule(format, list.maxBigAgendas))
  if (list.restricted.length) out.push(restrictedRule)
  if (list.pointLimit != null) out.push(pointsRule(list.pointLimit))
  if (Object.keys(list.penalty).length)
    out.push(msg('Each listed copy lowers your influence limit, to a minimum of 1.'))
  if (Object.keys(list.universal).length)
    out.push(msg('Each listed copy costs extra influence, even in faction.'))
  return out
}

export function cardRestrictions(card: Card, format: string): Message[] {
  const list = formatSpec(format)?.list
  const out: Message[] = []
  if (!list || !cards[card.id]) return out
  const { id } = card
  if (list.restricted.includes(id)) out.push(msg('Restricted title'))
  if (list.points[id]) out.push(msg('List points · {0}', list.points[id]))
  if (list.penalty[id]) out.push(msg('Influence limit −{0} per copy', list.penalty[id]))
  if (list.universal[id]) out.push(msg('+{0} influence per copy', list.universal[id]))
  if (list.copyLimits[id]) out.push(msg('Copies per deck · {0}', list.copyLimits[id]))
  return out
}

export function cardLegality(card: Card, format: string): 'legal' | 'banned' | 'outside' {
  if (historicalFormat(format)) {
    const { pool, list } = formatSpec(format)!
    if (!cards[card.id] || !inHistoryPool(pool.id, card.id)) return 'outside'
    if (list && (list.banned.includes(card.id) || list.bannedSubtypes.some(t => card.subtypes.includes(t))))
      return 'banned'
    return 'legal'
  }
  if (bans[format]?.has(card.id)) return 'banned'
  return card.formats.includes(format) ? 'legal' : 'outside'
}

// Printed deckbuilding abilities apply to the list, before a match exists.
type IdentityDeckRule = {
  singleton?: true
  factionAgendas?: 2
  excludedFaction?: string
  freeFirstProgram?: true
  twoPointAgendaLimit?: number
}
export const identityDeckRules: Record<string, IdentityDeckRule> = {
  ampere_cybernetics_for_anyone: { singleton: true, factionAgendas: 2 },
  reboot_gandiva_therapeutics_tailored_security: { twoPointAgendaLimit: 2 },
  nova_initiumia_catalyst_impetus: { singleton: true },
  custom_biotics_engineered_for_success: { excludedFaction: 'jinteki' },
  the_professor_keeper_of_knowledge: { freeFirstProgram: true },
}

for (const id of rebootIds) {
  const rule = identityDeckRules[baseDesign(id)]
  if (rule && !identityDeckRules[id]) identityDeckRules[id] = rule
}

// Collaboration agendas belong to either of their two printed factions.
export const cardFactions = (c: Card) => c.collaboration ?? [c.faction]

// Neutral cards have no faction, even with a neutral identity (CR 1.4.5).
export function outOfFaction(identity: Card | undefined, card: Card) {
  if (card.collaboration) return !identity || !card.collaboration.includes(identity.faction)
  return card.faction !== identity?.faction || card.faction.startsWith('neutral_')
}

export function copyLimit(identity: Card, card: Card, format?: string) {
  const limit = format && cards[card.id] && formatSpec(format)?.list?.copyLimits[card.id]
  const rule = identityDeckRules[identity.id]
  const agendaCap = card.type === 'agenda' && card.points === 2 ? rule?.twoPointAgendaLimit : undefined
  return Math.min(card.copies, rule?.singleton ? 1 : Infinity, limit || Infinity, agendaCap ?? Infinity)
}

export function factionLocked(identity: Card, card: Card) {
  const rule = identityDeckRules[identity.id]
  if (rule?.excludedFaction && cardFactions(card).includes(rule.excludedFaction)) return true
  return outOfFaction(identity, card) && card.influence === null &&
    !(rule?.factionAgendas && card.type === 'agenda')
}

// Real deals and simulated hidden piles must start from the same order
// even when storage or an import reorders the card counts.
export function deckCopies(deck: Deck['cards'], known?: Deck['cards']) {
  const copies: string[] = []
  for (const id of Object.keys(deck).sort()) {
    const n = deck[id] - (known?.[id] ?? 0)
    if (!Number.isSafeInteger(n) || n < 0) throw Error('Invalid card count for ' + id)
    for (let i = 0; i < n; i++) copies.push(id)
  }
  return copies
}

export function freeProgramCopy(identity: string, card?: Card) {
  return !!identityDeckRules[identity]?.freeFirstProgram && (!card || card.type === 'program')
}

// Alliance discounts inspect the decklist, never the evolving zones of a match.
export function printedInfluence(card: Card, counts?: Deck['cards']) {
  const cost = card.influence ?? 0
  if (!cost || !counts || !card.subtypes.includes('alliance')) return cost
  const total = (match: (c: Card) => boolean) => Object.entries(counts).reduce((n, [id, copies]) =>
    n + (cards[id] && Number.isSafeInteger(copies) && copies > 0 && match(cards[id]) ? copies : 0), 0)
  const free = card.id === 'mumba_temple' ? total(c => c.type === 'ice') <= 15
    : card.id === 'museum_of_history' ? total(() => true) >= 50
    : card.id === 'pad_factory' ? counts.pad_campaign >= 3
    : card.id === 'mumbad_virtual_tour' ? total(c => c.type === 'asset') >= 7
    : total(c => c.faction === card.faction && !c.subtypes.includes('alliance')) >= 6
  return free ? 0 : cost
}

export function deckStats(deck: Deck) {
  const id = cards[deck.identity]
  let size = 0,
    influence = 0,
    points = 0
  const list = historicalFormat(deck.format) ? formatSpec(deck.format)?.list : undefined
  let listPoints = 0, penalty = 0, universal = 0
  const restricted: string[] = []
  function include(key: string, n: number) {
    if (!list) return
    if (list.restricted.includes(key)) restricted.push(key)
    listPoints += list.points[key] ?? 0
    penalty += (list.penalty[key] ?? 0) * n
    universal += (list.universal[key] ?? 0) * n
  }
  if (id) include(id.id, 1)
  for (const [key, n] of Object.entries(deck.cards)) {
    const card = cards[key]
    if (!card || !Number.isSafeInteger(n) || n < 1) continue
    if (key !== deck.identity) include(key, n)
    size += n
    points += (card.points ?? 0) * n
    if (outOfFaction(id, card)) influence += (n - +freeProgramCopy(deck.identity, card)) * printedInfluence(card, deck.cards)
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
  const limit = id?.limit == null ? null : penalty ? Math.max(1, id.limit - penalty) : id.limit
  return {
    size, influence: influence + universal, points, minimum, limit, required,
    ...(list?.pointLimit != null && { listPoints, pointLimit: list.pointLimit }),
    ...(list?.restricted.length && { restricted }),
    ...(penalty > 0 && { penalty }),
    ...(universal > 0 && { universal }),
  }
}

export function validate(deck: Deck): string[] {
  return deckIssues(deck).map(english)
}

export function deckIssues(deck: Deck): Message[] {
  if (!deck || typeof deck.name !== 'string' || !deck.name.trim() || deck.name.length > 120)
    return [msg('Give the deck a name of 1 to 120 characters.')]
  if (typeof deck.format !== 'string' || !knownFormat(deck.format))
    return [msg('Choose a known format.')]
  if (deck.side !== 'runner' && deck.side !== 'corp') return [msg('Choose Runner or Corp.')]
  if (
    typeof deck.identity !== 'string' ||
    cards[deck.identity]?.type !== 'identity' ||
    cards[deck.identity].side !== deck.side
  )
    return [msg('Choose an identity for your side.')]
  if (!deck.cards || typeof deck.cards !== 'object' || Array.isArray(deck.cards))
    return [msg('Submit a list of card quantities.')]

  const { format, side } = deck
  const id = cards[deck.identity]
  const entries = Object.entries(deck.cards)
  if (fixedList(format)) {
    const template = decks[format + '-' + side]
    return template.identity === id.id &&
      entries.length === Object.keys(template.cards).length &&
      entries.every(([k, n]) => Object.hasOwn(template.cards, k) && template.cards[k] === n)
      ? []
      : [msg('Starter games require the exact NSG list. To customize it, change format and choose a faction identity.')]
  }

  const errors: Message[] = []
  const pinned = banLists[format]
  const list = pinned ?? formatSpec(format)?.list
  function checkCard(c: Card) {
    const status = cardLegality(c, format)
    if (status === 'banned') errors.push(msg('{0} is banned by {1}.', cardName(c), pinned?.heading ?? listName(formatSpec(format)?.list)))
    if (status === 'outside') errors.push(msg('{0} is ineligible for {1}.', cardName(c), formatName(format)))
  }
  checkCard(id)
  let big = 0
  const factionCap = identityDeckRules[id.id]?.factionAgendas
  const factionAgendas = new Map<string, number>()
  for (const [key, n] of entries) {
    const c = cards[key]
    if (!c) {
      errors.push(msg('Unknown card {0}.', opaque(key)))
      continue
    }
    if (c.type === 'identity' || c.side !== side) errors.push(msg('Remove {0} from your {1} deck.', cardName(c), msg(side)))
    checkCard(c)
    const cap = copyLimit(id, c, format)
    if (!Number.isSafeInteger(n) || n < 1 || n > cap)
      errors.push(msg('{0} requires a whole quantity of 1 to {1}, or remove it.', cardName(c), cap))
    if (c.type === 'agenda' && (c.points ?? 0) >= 3) big += n
    if (factionLocked(id, c)) errors.push(msg('{0} is faction-only.', cardName(c)))
    else if (factionCap && c.type === 'agenda' && !c.faction.startsWith('neutral_')) {
      factionAgendas.set(c.faction, (factionAgendas.get(c.faction) ?? 0) + 1)
    }
  }
  for (const [faction, count] of factionAgendas)
    if (factionCap && count > factionCap) errors.push(msg('{1} allows only two different {0} agendas.', msg(factions[faction]), cardAlias('Ampère')))
  if (side === 'corp' && list?.maxBigAgendas != null && big > list.maxBigAgendas)
    errors.push(msg('{0} You have {1}.', agendaRule(format, list.maxBigAgendas), big))
  const { size, minimum, limit, influence, required, points, restricted, listPoints, pointLimit } = deckStats(deck)
  if (restricted && restricted.length > 1)
    errors.push(msg('{0} · {1} / {2}', restrictedRule, cardName(cards[restricted[0]]), cardName(cards[restricted[1]])))
  if (pointLimit != null && listPoints! > pointLimit)
    errors.push(msg('{0} You have {1}.', pointsRule(pointLimit), listPoints!))
  if (size < minimum) errors.push(msg('Add {0} more cards to reach {1}.', minimum - size, minimum))
  if (limit !== null && influence > limit)
    errors.push(msg('Cut {0} influence to stay within {1}.', influence - limit, limit))
  if (side === 'corp' && (points < required || points > required + 1))
    errors.push(msg('Include {0} or {1} agenda points. You have {2}.', required, required + 1, points))
  return errors
}
