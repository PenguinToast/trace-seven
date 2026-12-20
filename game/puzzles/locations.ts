import type { Face } from '../types.ts'
import { serverZones } from '../engine/state.ts'

export const portableCopy = (zone: string, positions: number[]) => zone + '.' + positions.join('.hosted.')
type Seat<T> = { identity: T; hand?: T[]; discard?: T[]; scored?: T[]; other?: T[]; deck?: T[] | number }
type Board<T> = {
  corp: Seat<T>; runner: Seat<T>; rig?: T[]; servers?: { id: string; ice?: T[]; root?: T[] }[]
  run?: { temporaryIce?: T }
}

// Use the same one-based addresses for setup, the live opening and recorded
// decisions. A player's view has only a deck size, never private copy IDs.
export function positionCopies<T>(board: Board<T>, children: (card: T) => T[] | undefined) {
  const copies = new Map<string, T>()
  function zone(name: string, pile?: T[], parents: number[] = []) {
    pile?.forEach((card, i) => {
      const path = [...parents, i + 1]
      copies.set(portableCopy(name, path), card)
      const hosted = children(card)
      if (hosted?.length) zone(name, hosted, path)
    })
  }
  for (const s of board.servers ?? []) for (const name of serverZones) zone(s.id + '.' + name, s[name])
  // Break and grip payments can target the current public encounter.
  // Never name the originating hand or deck position in a puzzle line.
  if (board.run?.temporaryIce) copies.set('encounter.1', board.run.temporaryIce)
  zone('rig', board.rig)
  for (const side of ['corp', 'runner'] as const) {
    const seat = board[side], corp = side === 'corp'
    zone(corp ? 'hq' : 'grip', seat.hand)
    zone(corp ? 'archives' : 'heap', seat.discard)
    if (Array.isArray(seat.deck)) zone(corp ? 'rd' : 'stack', seat.deck)
    zone(side + '.scored', seat.scored)
    zone(side + '.other', seat.other)
    zone(side + '.identity', [seat.identity])
  }
  return copies
}

export type CardPosition = Pick<Face, 'id'> & { position: number }
type Located = { face: Face; path: CardPosition[] }

// The live view, recovered board and replay all preserve hosted[] order.
// Each step is relative to its immediate parent, including facedown copies.
export function* pilePositions(pile: (Face | string)[], parents: CardPosition[] = []): Generator<Located> {
  for (const [i, face] of pile.entries()) {
    if (typeof face === 'string') continue
    const path = [...parents, { id: face.id, position: i + 1 }]
    yield { face, path }
    if (face.hosted) yield* pilePositions(face.hosted, path)
  }
}
