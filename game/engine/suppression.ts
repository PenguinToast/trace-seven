import { cards } from '../catalog.ts'
import type { Face } from '../types.ts'
import { cardName, msg, type Message } from './messages.ts'

const durations = {
  event: 'until this event finishes resolving',
  run: 'while this run targets this server',
  corpTurn: 'until the end of this turn',
  nextCorpTurn: 'through the end of the next Corp turn',
} as const

// The source and duration here are already visible to this seat.
export function suppressionMessage({ source, until }: NonNullable<Face['suppressed']>) {
  return msg('{0} · Abilities disabled {1}', cardName(cards[source]), msg(durations[until]))
}

export const attachmentSuppression = (source: Message) =>
  msg('{0} · Only printed subroutines remain while hosted', source)
