import { createContext, useContext } from 'react'
import { cards } from '../../catalog.ts'
import { styleCatalog } from '../../cardStyles.ts'
import { mediaUrl } from '../../mediaUrl.ts'

export type Artwork = (art: string) => string
export const originalArt: Artwork = art => art
export const ArtworkContext = createContext(originalArt)
export const useCardArt = () => useContext(ArtworkContext)

// Resolve a player's art once per selection, after the game has decided
// which faces are visible. Each view can use its own resolver.
export function artworkFor(equipped: string[], motion = false): Artwork {
  if (!equipped.length) return originalArt
  const images = new Map<string, string>()
  for (const id of equipped) {
    for (const print of styleCatalog.get(id)?.prints ?? []) {
      const card = cards[print.card]
      const face = print.face ? card?.faces[print.face - 1] : card
      if (face) images.set(face.art, mediaUrl(motion && print.motion ? print.motion : print.art))
    }
  }
  return art => images.get(art) ?? art
}
