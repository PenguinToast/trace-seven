import { createContext, useContext } from 'react'
import translatedArt from '../../data/translatedArt.json' with { type: 'json' }
import type { Locale } from '../i18n/messages.ts'
import { cards } from '../../catalog.ts'
import { styleCatalog } from '../../cardStyles.ts'
import { rememberPrintSizes } from './cardArt.ts'
import { historicalImages } from '../../historicalPrints.ts'
import { mediaUrl } from '../../mediaUrl.ts'

export type Artwork = (art: string) => string
export const originalArt: Artwork = art => art
export const ArtworkContext = createContext(originalArt)
export const useCardArt = () => useContext(ArtworkContext)

// Resolve a player's art once per selection, after the game has decided
// which faces are visible. Each view can use its own resolver.
const localized: Partial<Record<Locale, Record<string, string>>> = translatedArt
export function translatedPrinting(locale: Locale, code: string) {
  const pair = historicalImages(locale, code)
  if (pair) {
    rememberPrintSizes(pair[0], pair[1])
    return pair[0]
  }
  // The English stock printing is the original image on the card. Every
  // other language must have its own printing, including reverse faces.
  if (locale === 'en') return
  const printing = localized[locale]?.[code]
  if (!printing) throw Error('Missing card printing: ' + locale + ' ' + code)
  return printing
}

export function artworkFor(equipped: string[], motion = false, locale: Locale = 'en'): Artwork {
  const images = new Map<string, string>()
  for (const c of Object.values(cards)) {
    const front = translatedPrinting(locale, c.code)
    if (front) images.set(c.art, front)
    for (const [i, face] of c.faces.entries()) {
      const path = translatedPrinting(locale, c.code + '/' + (i + 1))
      if (path) images.set(face.art, path)
    }
  }
  // An explicitly equipped alternate printing wins over localized stock.
  for (const id of equipped) {
    for (const print of styleCatalog.get(id)?.prints ?? []) {
      const card = cards[print.card]
      const face = print.face ? card?.faces[print.face - 1] : card
      if (face) images.set(face.art, mediaUrl(motion && print.motion ? print.motion : print.art))
    }
  }
  return art => images.get(art) ?? art
}
