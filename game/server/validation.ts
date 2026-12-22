import { cardName, english, joinMessages, msg, type Message } from '../engine/messages.ts'
import { nativeValidDeck } from '../engine/native.ts'
import { DatabaseError } from 'pg'
import { cards, knownFormat, deckIssues, type Deck } from '../catalog.ts'
import { isCardBack } from '../protocol.ts'
import { isPrinting, validPrintings, type Printings } from '../poolPrintings.ts'
import { supported } from '../registry.ts'
import type { Side } from '../types.ts'
import { publicOrigin } from './network.ts'

// Keep rejection categories fixed. Failure traces handle message redaction
// separately, so never interpolate credentials or raw request data here.
export type Rejection = 'stale_board' | 'match_over' | 'unavailable_action' | 'session' | 'missing_receipt' | 'open_limit'
  | 'rate_limit' | 'receipt_conflict' | 'table_unavailable' | 'expired' | 'heist_changed' | 'heist_ended' | 'stale_log'

export class Invalid extends Error {
  readonly detail?: Message
  readonly rejection?: Rejection
  constructor(message: string | Message, rejection?: Rejection) {
    super(typeof message === 'string' ? message : english(message))
    this.rejection = rejection
    if (typeof message !== 'string') this.detail = message
  }
}
export const roomUnavailable = 'Table unavailable. The room may have closed or the match may have started.'
export const missingReceipt = 'Could not confirm the previous request. Check the table before trying again.'
export function report(error: unknown) {
  // PostgreSQL error details can contain complete rows, including private hands.
  if (error instanceof DatabaseError) console.error('PostgreSQL error', error.code, error.constraint || '')
  // Parser errors and engine exceptions can quote input or private card data.
  else console.error('Game operation failed', error instanceof Error ? error.name : 'Unknown error')
}
export function check(value: unknown, message: string | Message = 'Invalid request', rejection?: Rejection): asserts value {
  if (!value) throw new Invalid(message, rejection)
}
export type Fields = Record<string, unknown>

export function isRecord(value: unknown): value is Fields {
  return !!value && typeof value === 'object' && !Array.isArray(value)
}

export function selectSide(s: unknown): Side {
  check(s === 'corp' || s === 'runner')
  return s
}

export function selectCardBack(value: unknown) {
  check(value === undefined || isCardBack(value), 'Unknown card back')
  return value
}

export function selectPrintings(value: unknown) {
  check(value === undefined || validPrintings(value), 'Unknown profile artwork.')
  return value
}

// Store only this player's selected designs in this deck. Ignore saved
// codes an older replica may not recognize and never trust a rival's pin.
export function deckPrintings(side: Side, deck?: Deck, choices?: Printings) {
  const pins: Printings = {}
  if (deck && choices) for (const [id, code] of Object.entries(choices)) {
    if (cards[id]?.side === side && (id === deck.identity || deck.cards[id] > 0) && isPrinting(id, code))
      pins[id] = code
  }
  return pins
}

// Values persisted in JSON must survive PostgreSQL field extraction. Public
// labels also reject controls and directional overrides that can disguise names.
export function plain(value: unknown, max: number, multiline = false): value is string {
  if (typeof value !== 'string' || value.length > max) return false
  return !/[\p{Cc}\p{Cs}\p{Bidi_Control}]/u.test(multiline ? value.replace(/[\n\t]/g, '') : value)
}

export function identifier(value: unknown): value is string {
  return typeof value === 'string' && /^[a-zA-Z0-9_-]{1,80}$/.test(value)
}

export function cleanDeck(d: unknown, side: Side, requiredFormat?: string): Deck {
  check(isRecord(d))
  const { name, format, identity } = d
  check(
    d.side === side &&
      plain(name, 120) &&
      typeof format === 'string' &&
      knownFormat(format) &&
      (requiredFormat === undefined || requiredFormat === format) &&
      typeof identity === 'string' &&
      Object.hasOwn(cards, identity) &&
      isRecord(d.cards),
  )
  const counts: Deck['cards'] = {}
  for (const [key, n] of Object.entries(d.cards)) {
    check(Object.hasOwn(cards, key) && typeof n === 'number' && Number.isInteger(n) && n > 0 && n <= 99)
    counts[key] = n
  }
  if (publicOrigin)
    check(Object.values(counts).reduce((sum, n) => sum + n, 0) <= 120, 'Hosted games allow up to 120 cards per deck.')
  const deck = { identity, side, format, cards: counts, name }
  for (const key of [identity, ...Object.keys(counts)])
    if (!supported.has(key)) throw new Invalid(msg('{0} is unavailable in this version.', cardName(cards[key])))
  const errors = registrationIssues(deck)
  if (errors.length) throw new Invalid(joinMessages(errors, ' • '))
  return deck
}

// Rust checks current and archived editions. The shared catalog also
// supplies localized explanations and handles older worker builds.
export function registrationIssues(deck: Deck) {
  return nativeValidDeck?.(deck) ? [] : deckIssues(deck)
}
