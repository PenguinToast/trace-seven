import { createContext, createElement, useContext, useMemo, type ReactNode } from 'react'
import type { Locale } from '../i18n/messages.ts'
import { cards, type Card } from '../../catalog.ts'
import { styleCatalog } from '../../cardStyles.ts'
import { cardPrintings, type Printings } from '../../poolPrintings.ts'
import { mediaUrl } from '../../mediaUrl.ts'
import { selectedPrint, printArt, translatedPrinting } from './printings.ts'
import { fullArt } from './cardArt.ts'

export { translatedPrinting } from './printings.ts'
export type Artwork = ((art: string) => string) & {
  forFormats?: (corp?: string, runner?: string) => Artwork
  withPrintings?: (choices: Printings) => Artwork
  corp?: string
  runner?: string
}
type ScopedArtwork = Artwork & Required<Pick<Artwork, 'forFormats' | 'withPrintings'>>
export const originalArt: Artwork = art => art
export const ArtworkContext = createContext(originalArt)
export const useCardArt = () => useContext(ArtworkContext)
export const useArtFormat = (card: Card) => useCardArt()[card.side]

export function usePoolArtwork(corp?: string, runner?: string) {
  const art = useCardArt()
  return useMemo(() => art.corp === corp && art.runner === runner ? art :
    art.forFormats?.(corp, runner) ?? art, [art, corp, runner])
}

export function DeckArtwork({ format, children }: { format: string; children: ReactNode }) {
  return createElement(ArtworkContext.Provider, { value: usePoolArtwork(format, format) }, children)
}

// The document-level hover / long-press preview gets raw paths from log
// entries and card mentions. Read the same scope as the rendered cards.
export function previewArt(art: Artwork, el: HTMLElement, thumb: string) {
  if (el.hasAttribute('data-printing')) return thumb
  const scope = el.closest<HTMLElement>('[data-art-corp], [data-art-runner], [data-art-deck]')?.dataset
  if (!scope || !art.forFormats) return art(thumb)
  return art.forFormats(scope.artCorp ?? scope.artDeck, scope.artRunner ?? scope.artDeck)(thumb)
}

const reprints = new Map<string, Card>()
for (const id of Object.keys(cardPrintings)) {
  const card = cards[id]
  reprints.set(card.art, card)
  reprints.set(fullArt(card.art), card)
}

// Only visible art paths enter the resolver. Every deck shares the stock
// lookup and viewer preferences. Resolve reprints lazily in each scope.
export function artworkFor(equipped: string[], motion = false, locale: Locale = 'en', choices: Printings = {}): ScopedArtwork {
  const images = new Map<string, string>()
  for (const c of Object.values(cards)) {
    if (!cardPrintings[c.id]) {
      const front = translatedPrinting(locale, c.code)
      if (front) images.set(c.art, front)
    }
    for (const [i, face] of c.faces.entries()) {
      const path = translatedPrinting(locale, c.code + '/' + (i + 1))
      if (path) images.set(face.art, path)
    }
  }
  for (const id of equipped) {
    for (const print of styleCatalog.get(id)?.prints ?? []) {
      const c = cards[print.card]
      const face = print.face ? c?.faces[print.face - 1] : c
      if (face) images.set(face.art, mediaUrl(motion && print.motion ? print.motion : print.art))
    }
  }
  function scoped(choices: Printings, corp?: string, runner?: string): ScopedArtwork {
    const cache = new Map<string, string>()
    const resolve = (art: string) => {
      const known = images.get(art) ?? cache.get(art)
      if (known) return known
      const c = reprints.get(art)
      if (!c) return art
      const { code } = selectedPrint(c, c.side === 'corp' ? corp : runner, choices[c.id])
      const image = printArt(code, locale)
      cache.set(c.art, image)
      if (art === c.art) return image
      const full = fullArt(image)
      cache.set(art, full)
      return full
    }
    return Object.assign(resolve, {
      corp, runner,
      forFormats: (corp?: string, runner?: string) => scoped(choices, corp, runner),
      withPrintings: (pins: Printings) => scoped(pins, corp, runner),
    })
  }
  return scoped(choices)
}
