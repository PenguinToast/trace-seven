import { english, type Message } from '../engine/messages.ts'
import { cards, type Deck } from '../catalog.ts'
import { isPrinting, type Printings } from '../poolPrintings.ts'
import type { Side } from '../types.ts'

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

export function check(value: unknown, message: string | Message = 'Invalid request', rejection?: Rejection): asserts value {
  if (!value) throw new Invalid(message, rejection)
}
export type Fields = Record<string, unknown>

export function isRecord(value: unknown): value is Fields {
  return !!value && typeof value === 'object' && !Array.isArray(value)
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
