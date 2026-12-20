import { opaque, cardName, msg, named } from '../engine/messages.ts'
import { MessageError } from '../engine/messageError.ts'
import { catalogOnly, cards, type Card, type Deck } from '../catalog.ts'
import reboot from '../data/rebootPools.json' with { type: 'json' }
import olderPrintings from '../data/olderPrintings.json' with { type: 'json' }
import { canonicalSpelling, identityName, originalIdentityName } from './cards/names.ts'
import type { LocalizeCard } from './workshop/search.ts'

const printings = new Map(Object.values(cards).map(card => [card.code, card]))
for (const [code, id] of Object.entries(olderPrintings)) printings.set(code, cards[id])

// Only a RetekiDB link can assign the original Core through Data and
// Destiny numbers to patches. Files and ordinary links use FFG numbers.
const retekiCodes: Readonly<Record<string, string>> = reboot.codes
for (const [code, id] of Object.entries(retekiCodes))
  if (code.startsWith('5') && !printings.has(code)) printings.set(code, cards[id])

export function resolvePrinting(code: string): Card | undefined {
  // Some exports treat printing IDs as numbers and lose the leading zero.
  const card = printings.get(code.padStart(5, '0'))
  return card && !catalogOnly(card) ? card : undefined
}

export function importedName(name: string, identity: Card, localize?: LocalizeCard) {
  const cleaned = name.replace(/[\s\p{Cc}\p{Cs}\p{Bidi_Control}]+/gu, ' ').trim()
    .slice(0, 120).replace(/\p{Cs}$/u, '').trimEnd()
  if (cleaned) return cleaned
  return localize ? identityName(localize(identity).title, identity) : originalIdentityName(canonicalSpelling(identity)) + ' · imported'
}

function record(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === 'object' && !Array.isArray(value)
}

// Accept a public API response or one exported deck. The Workshop validates
// legality in the chosen format so players can still repair an older list.
export function parseNetrunnerDBDeck(
  payload: unknown, format: string, localize?: LocalizeCard, source: 'netrunnerdb' | 'reteki' = 'netrunnerdb',
): Deck {
  let deck = payload
  if (record(payload) && 'data' in payload) {
    if (payload.success === false || !Array.isArray(payload.data) || !payload.data.length)
      throw Error('No deck found. Check that it’s public or paste the decklist as text.')
    if (payload.data.length !== 1) throw Error('Import one NetrunnerDB deck at a time.')
    deck = payload.data[0]
  }
  if (!record(deck) || !record(deck.cards))
    throw Error('Expected a NetrunnerDB deck with card quantities. Try pasting the decklist as text.')

  let identity: Card | undefined
  const counts: Deck['cards'] = {}
  const missing: string[] = []
  for (const [code, quantity] of Object.entries(deck.cards)) {
    if (!/^\d{1,5}$/.test(code)) throw Error('Expected NetrunnerDB printing codes. Try pasting the decklist as text.')
    const card = source === 'reteki' ? cards[retekiCodes[code.padStart(5, '0')]] : resolvePrinting(code)
    if (!card) {
      missing.push(code)
      continue
    }
    if (card.type === 'identity') {
      if (identity || quantity !== 1) throw Error('Include exactly one copy of one identity.')
      identity = card
      continue
    }
    const previous = counts[card.id] ?? 0
    if (typeof quantity !== 'number' || !Number.isInteger(quantity) || quantity < 1 || quantity + previous > 99)
      throw new MessageError(named('Check {card}. Use 1 to 99 copies across all printings.', { card: cardName(card) }))
    counts[card.id] = previous + quantity
  }
  if (missing.length) {
    const first = opaque(missing.slice(0, 5).join(', '))
    const codes = missing.length > 5 ? msg('{0} {1}', first, msg('and {0} more', missing.length - 5)) : first
    if (source === 'reteki') throw new MessageError(msg('{0} · {1}', msg('Unknown card'), codes))
    throw new MessageError(named('Unavailable NetrunnerDB cards · {codes}. Replace them before importing.', { codes }))
  }
  if (!identity) throw Error('Include the identity in the NetrunnerDB decklist.')
  return {
    name: importedName(typeof deck.name === 'string' ? deck.name : '', identity, localize),
    identity: identity.id,
    side: identity.side,
    format,
    cards: counts,
  }
}
