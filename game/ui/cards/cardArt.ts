import { cards } from '../../catalog.ts'
import data from '../../data/cardArt.json' with { type: 'json' }

// Keep presentation assets separate from the card definitions hashed into replay versions.
const hashes: Record<string, string[]> = data
const originals = new Map<string, string>()
for (const card of Object.values(cards)) {
  const faces = [card, ...card.faces]
  for (const [i, face] of faces.entries()) {
    const hash = hashes[card.code]?.[i]
    if (hash) originals.set(face.art, `/art/objects/${hash.slice(0, 2)}/${hash}.webp`)
  }
}

export function fullArt(art: string) {
  return originals.get(art) ?? art
}
