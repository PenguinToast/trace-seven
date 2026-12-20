import { createContext, createElement, useContext, useMemo, type ReactNode } from 'react'
import type { Snapshot, Tape } from '../../protocol.ts'
import type { Locale } from '../i18n/messages.ts'
import { cards, formatSpec, historicalFormat, generatedIds, type Card } from '../../catalog.ts'
import { inHistoryPool } from '../../formatHistory.ts'
import { requestHistoricalRules } from './historicalRules.ts'
import { styleCatalog } from '../../cardStyles.ts'
import { cardPrintings, type Printings } from '../../poolPrintings.ts'
import { mediaUrl } from '../../mediaUrl.ts'
import { selectedPrint, printArt, translatedPrinting } from './printings.ts'
import { fullArt } from './cardArt.ts'

export { translatedPrinting } from './printings.ts'
export type Artwork = ((art: string) => string) & {
  forFormats?: (corp?: string, runner?: string) => Artwork
  forMatch?: (corp?: string, runner?: string, choices?: Printings) => Artwork
  bindPreview?: (el: HTMLElement | null) => (() => void) | undefined
  printings?: Printings
  locked?: boolean
  withPrintings?: (choices: Printings) => Artwork
  corp?: string
  runner?: string
}
type ScopedArtwork = Artwork & Required<Pick<Artwork, 'forFormats' | 'withPrintings' | 'forMatch'>>
export const originalArt: Artwork = art => art
export const ArtworkContext = createContext(originalArt)
// Scope names alongside art, but keep the flag stable when artwork changes.
export const RebootNames = createContext(false)
export const rebootFormat = (format?: string) => !!format && formatSpec(format)?.pool.family === 'reboot'
export const useCardArt = () => useContext(ArtworkContext)
export const useArtFormat = (card: Card) => useCardArt()[card.side]

export function usePrintSelection(card: Card) {
  const art = useCardArt()
  return { code: art.printings?.[card.id], locked: !!art.locked }
}

export function useMatchArtwork(corp?: string, runner?: string, printings?: Printings) {
  const art = useCardArt()
  // Live snapshots may repeat the same choices on every move. Keep the
  // resolver and its image cache until a newly visible printing changes it.
  const key = useMemo(() => JSON.stringify(printings), [printings])
  return useMemo(() => art.forMatch?.(corp, runner, printings) ?? art, [art, corp, runner, key])
}

export function MatchArtwork({ snap, tape, children }: { snap: Snapshot; tape?: Tape; children: ReactNode }) {
  const formats = tape?.deckFormats ?? snap.brief.deckFormats
  const art = useMatchArtwork(formats?.corp, formats?.runner, tape ? tape.printings : snap.printings)
  if (historicalPool(formats?.corp) || historicalPool(formats?.runner)) requestHistoricalRules()
  const reboot = rebootFormat(formats?.corp) && rebootFormat(formats?.runner)
  return createElement(RebootNames.Provider, { value: reboot },
    createElement(ArtworkContext.Provider, { value: art }, children))
}

// An earlier list can use the same current card pool. Only prepare rules
// at the deal if the actual pool admits designs from the older catalog.
const historicalPools = new Map<string, boolean>()
function historicalPool(format?: string) {
  if (!format || !historicalFormat(format)) return format === 'unlimited'
  const { id } = formatSpec(format)!.pool
  if (!historicalPools.has(id)) historicalPools.set(id, [...generatedIds].some(card => inHistoryPool(id, card)))
  return historicalPools.get(id)
}

export function usePoolArtwork(corp?: string, runner?: string) {
  const art = useCardArt()
  return useMemo(() => art.corp === corp && art.runner === runner ? art :
    art.forFormats?.(corp, runner) ?? art, [art, corp, runner])
}

export function DeckArtwork({ format, children }: { format: string; children: ReactNode }) {
  return createElement(RebootNames.Provider, { value: rebootFormat(format) },
    createElement(ArtworkContext.Provider, { value: usePoolArtwork(format, format) }, children))
}

// Portals and the global pointer listener need the exact same live resolver
// as their React subtree, without copying any seat preferences into the DOM.
const previews = new WeakMap<HTMLElement, Artwork>()
function bindPreview(el: HTMLElement | null, art: Artwork) {
  if (!el) return
  el.dataset.artScope = ''
  previews.set(el, art)
  return () => { previews.delete(el); delete el.dataset.artScope }
}

// The document-level hover / long-press preview gets raw paths from log
// entries and card mentions. Read the same scope as the rendered cards.
export function previewArt(art: Artwork, el: HTMLElement, thumb: string) {
  if (el.hasAttribute('data-printing')) return thumb
  const root = el.closest<HTMLElement>('[data-art-scope]')
  if (root) art = previews.get(root) ?? art
  if (art.locked) return art(thumb)
  const scope = el.closest<HTMLElement>('[data-art-corp], [data-art-runner], [data-art-deck]')?.dataset
  if (!scope || !art.forFormats) return art(thumb)
  return art.forFormats(scope.artCorp ?? scope.artDeck, scope.artRunner ?? scope.artDeck)(thumb)
}

const reprints = new Map<string, Card>()
const stockCodes = new Map<string, string>()
for (const card of Object.values(cards)) {
  if (cardPrintings[card.id]) {
    reprints.set(card.art, card)
    reprints.set(fullArt(card.art), card)
  } else stockCodes.set(card.art, card.code)
  for (const [i, face] of card.faces.entries()) stockCodes.set(face.art, card.code + '/' + (i + 1))
}

// Only visible art paths enter the resolver. Every deck shares the stock
// lookup and viewer preferences. Don't request historical prints just
// because an old card exists in the catalog.
export function artworkFor(equipped: string[], motion = false, locale: Locale = 'en', choices: Printings = {}): ScopedArtwork {
  const images = new Map<string, string>()
  for (const id of equipped) {
    for (const print of styleCatalog.get(id)?.prints ?? []) {
      const c = cards[print.card]
      const face = print.face ? c?.faces[print.face - 1] : c
      if (face) images.set(face.art, mediaUrl(motion && print.motion ? print.motion : print.art))
    }
  }
  function scoped(choices: Printings, corp?: string, runner?: string, locked = false): ScopedArtwork {
    const cache = new Map<string, string>()
    const resolve = (art: string) => {
      const known = images.get(art) ?? cache.get(art)
      if (known) return known
      const stock = stockCodes.get(art)
      if (stock) {
        const image = translatedPrinting(locale, stock) ?? art
        images.set(art, image)
        return image
      }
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
      corp, runner, locked, printings: choices,
      bindPreview: (el: HTMLElement | null) => bindPreview(el, resolve),
      forFormats: (corp?: string, runner?: string) => locked ? resolve : scoped(choices, corp, runner),
      withPrintings: (pins: Printings) => locked ? resolve : scoped(pins, corp, runner),
      forMatch: (corp?: string, runner?: string, pins: Printings = {}) => scoped(pins, corp, runner, true),
    })
  }
  return scoped(choices)
}
