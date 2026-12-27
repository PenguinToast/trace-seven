import { atCursor, type EventCursor } from '../engine/eventWindow.ts'
import { cardHints } from '../registry.ts'
import type { BoardEvent, Side, View } from '../types.ts'
import type { Memory } from './memory.ts'

// Empty strings are unseen positions in a filtered menu. Never keep
// physical handles, or treat a search of the whole pile as an ordered look.
export type RevealedCards = {
  side: Side
  top: string[]
  size: number
  // Distinct prints in the opposing hand, without order or copy IDs.
  hand?: string[]
  handSize: number
  cursor: EventCursor
  steals?: TurnSteals
  psi?: { id: string; limit: number; bid: number }[]
  contest?: { id: string; limit: number }
  access?: { index: number; retained: number }
  pick?: number
  declined?: number
}
// A multiaccess or a long encounter can push a payment or steal out
// of the public event window before the next run on the same turn.
type TurnSteals = { turn: number; active: Side; taken?: 'archives' | 'ordinary'; denied?: string[] }

function recordSteal(v: View, previous: TurnSteals | undefined, e: BoardEvent): TurnSteals | undefined {
  if (e.kind === 'turn') return
  if (e.kind === 'steal') {
    const taken = e.from === 'archives' && previous?.taken !== 'ordinary' ? 'archives' : 'ordinary'
    return { ...previous, turn: v.turn, active: v.active, taken }
  }
  if (e.kind === 'effect' && e.type === 'payment' && e.cause?.kind === 'card' &&
      cardHints[e.cause.id]?.denyCentralSteal)
    return { ...previous, turn: v.turn, active: v.active, denied: [...previous?.denied ?? [], e.cause.id] }
  return previous
}

export function turnSteals(v: View, m: Memory) {
  const known = knownCards(v, m)?.steals
  if (known) return known.turn === v.turn && known.active === v.active ? known : undefined
  // Standalone hints only know the public events in this view.
  return v.events?.reduce<TurnSteals | undefined>((prior, e) => recordSteal(v, prior, e), undefined)
}

export function knownCards(v: View, m: Memory) {
  const known = m.revealed
  return known?.side === v.side && atCursor(v, known.cursor) ? known : undefined
}
