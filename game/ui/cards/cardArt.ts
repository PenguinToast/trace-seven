import cards from '../../data/cards.json' with { type: 'json' }
import data from '../../data/cardArt.json' with { type: 'json' }

// Keep presentation assets separate from the card definitions hashed into replay versions.
const hashes: Record<string, string[]> = data
const originals = new Map<string, string>()
for (const card of cards) {
  const faces = [card, ...card.faces]
  for (const [i, face] of faces.entries()) {
    const hash = hashes[card.code]?.[i]
    if (hash) originals.set(face.art, face.art.startsWith('/static/')
      ? `/static/${hash}.webp` : `/art/objects/${hash.slice(0, 2)}/${hash}.webp`)
  }
}

export function fullArt(art: string) {
  return originals.get(art) ?? art
}

// A stacked card's action button occupies only its exposed edge. Flights
// and previews measure the full piece of art, including the overhang.
export function cardSurface(face: Element) {
  return face.closest('.rootStack, [data-rig-stack="strip"], .site[data-copy-strip]')
    ? face.querySelector('.cardart, .cardback') ?? face : face
}
