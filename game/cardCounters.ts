import type { Face } from './types.ts'

export const cardCounterKinds = ['advancement', 'agenda', 'credit', 'power', 'virus', 'badPub'] as const
export type CardCounter = typeof cardCounterKinds[number]

// The board shows both kinds of bad publicity together. Keep the two
// balances distinct in saved positions, where their rules differ.
export function counterOn(card: string | Pick<Face, 'counters'>, kind: CardCounter) {
  const counters = typeof card === 'string' ? undefined : card.counters
  return (counters?.[kind] ?? 0) + (kind === 'badPub' ? counters?.hostedBadPub ?? 0 : 0)
}
