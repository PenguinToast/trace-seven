import type { Face } from '../types.ts'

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
