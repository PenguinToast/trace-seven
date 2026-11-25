import { DatabaseError } from 'pg'
import { cards, formats, validate, type Deck } from '../catalog.ts'
import { sides } from '../protocol.ts'
import { supported } from '../registry.ts'
import type { Side } from '../types.ts'
import { publicOrigin } from './network.ts'

export class Invalid extends Error {}
export function report(error: unknown) {
  // PostgreSQL error details can contain complete rows, including private hands.
  if (error instanceof DatabaseError) console.error('PostgreSQL error', error.code, error.constraint || '')
  // Parser errors and engine exceptions can quote input or private card data.
  else console.error('Game operation failed', error instanceof Error ? error.name : 'Unknown error')
}
export function check(value: unknown, message = 'Invalid request'): asserts value {
  if (!value) throw new Invalid(message)
}
export function selectSide(s: Side) {
  check(sides.includes(s))
  return s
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

export function cleanDeck(d: Deck, s: Side, f: string): Deck {
  check(
    d &&
      d.side === s &&
      plain(d.name, 120) &&
      typeof f === 'string' &&
      Object.hasOwn(formats, f) &&
      f === d.format &&
      typeof d.identity === 'string' &&
      Object.hasOwn(cards, d.identity) &&
      d.cards &&
      !Array.isArray(d.cards) &&
      typeof d.cards === 'object',
  )
  for (const [k, n] of Object.entries(d.cards))
    check(Object.hasOwn(cards, k) && Number.isInteger(n) && n > 0 && n <= 99)
  if (publicOrigin)
    check(Object.values(d.cards).reduce((sum, n) => sum + n, 0) <= 120, 'Hosted games allow up to 120 cards per deck.')
  const deck = { identity: d.identity, side: s, format: f, cards: d.cards, name: d.name }
  for (const k of [d.identity, ...Object.keys(d.cards)])
    check(supported.has(k), cards[k].title + ' is unavailable in this version.')
  const errors = validate(deck)
  check(!errors.length, errors.join(' • '))
  return deck
}
