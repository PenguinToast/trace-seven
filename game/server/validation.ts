import { DatabaseError } from 'pg'
import { cards, formats, validate, type Deck } from '../catalog.ts'
import { sides } from '../protocol.ts'
import { supported } from '../registry.ts'
import type { Side } from '../types.ts'

export class Invalid extends Error {}
export function report(error: unknown) {
  // PostgreSQL error details can contain complete rows, including private hands.
  if (error instanceof DatabaseError) console.error('PostgreSQL error', error.code, error.constraint || '')
  else console.error(error)
}
export function check(value: unknown, message = 'Invalid request'): asserts value {
  if (!value) throw new Invalid(message)
}
export function selectSide(s: Side) {
  check(sides.includes(s))
  return s
}
export function cleanDeck(d: Deck, s: Side, f: string): Deck {
  check(
    d &&
      d.side === s &&
      Object.hasOwn(formats, f) &&
      f === d.format &&
      Object.hasOwn(cards, d.identity) &&
      d.cards &&
      typeof d.cards === 'object',
  )
  for (const [k, n] of Object.entries(d.cards))
    check(Object.hasOwn(cards, k) && Number.isInteger(n) && n > 0 && n <= 99)
  const deck = { identity: d.identity, side: s, format: f, cards: d.cards, name: d.name }
  for (const k of [d.identity, ...Object.keys(d.cards)])
    check(supported.has(k), cards[k].title + ' is unavailable in this version.')
  const errors = validate(deck)
  check(!errors.length, errors.join(' • '))
  return deck
}
