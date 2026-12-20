import { originalArtUrl } from '../../mediaUrl.ts'
import { workshopCards as cards } from '../../catalog.ts'
import type { Language } from '../i18n/translator.ts'
import rebootArtists from '../../data/rebootArtists.json' with { type: 'json' }
import data from '../../data/cardArt.json' with { type: 'json' }

// A few originals and the community Reboot prints have different credits. Use the printed
// attribution (with the artist's current name) on the face and in the
// picker, without changing metadata hashed into old games.
export function printedArtist(code: string) {
  if (Object.hasOwn(rebootArtists, code)) return rebootArtists[code as keyof typeof rebootArtists]
  // Reboot uses the Creation and Control illustration, not the NSG reprint.
  if (code === '73009') return 'Ed Mattinian'
  if (code === '12006') return 'Mia Siergiejew'
  if (code === '31080') return 'Zoe Cohen & Alexis Spicer'
}

// Keep presentation assets separate from the card definitions hashed into replay versions.
const hashes: Record<string, string[]> = data
const originals = new Map<string, string>()
const facesByArt = new Map<string, { id: string; face: number }>()
for (const card of Object.values(cards)) {
  const faces = [card, ...card.faces]
  for (const [i, face] of faces.entries()) {
    const hash = hashes[card.code]?.[i]
    const ref = { id: card.id, face: i }
    facesByArt.set(face.art, ref)
    if (hash) {
      const full = originalArtUrl(hash)
      originals.set(face.art, full)
      facesByArt.set(full, ref)
    }
  }
}

// A preview can receive either the thumbnail or the full-size image from
// the log. Translated printings and hidden cards never enter this lookup.
export function previewTranslation(art: string, language: Language) {
  if (language.locale === 'en') return
  const ref = facesByArt.get(art)
  if (!ref) return
  const card = language.card(cards[ref.id])
  return ref.face ? card.faces[ref.face - 1] : card
}

// Localized stock belongs to a specific language and face. Register it on
// selection so inspection can reuse the same thumbnail-to-original lookup.
export function rememberPrintSizes(thumb: string, large: string) {
  originals.set(thumb, large)
}

export function fullArt(art: string) {
  return originals.get(art) ?? art
}

// Track successful thumbnail loads by the exact original, including its
// printing and face. Keep URLs only, bounded by the catalog. No DOM scan,
// image prefetch or lookup by a possibly hidden card identity.
const loaded = new Map<string, string>()

export function rememberCardPrint(event: Event) {
  const img = event.target
  if (!(img instanceof HTMLImageElement)) return
  const thumb = img.getAttribute('src')
  const full = thumb && originals.get(thumb)
  if (full && img.currentSrc === img.src) loaded.set(full, thumb)
}

// The image box already has the print's aspect ratio. Paint the cached
// thumbnail under it while the browser decodes the original. Use a fresh
// image per source so a late response can't replace a newer selection.
export function showLoadedPrint(img: HTMLImageElement | null) {
  if (!img || (img.complete && img.naturalWidth)) return
  const thumb = loaded.get(img.getAttribute('src') ?? '')
  if (!thumb) return
  img.style.background = 'center / 100% 100% no-repeat url("' + thumb + '")'
  img.addEventListener('load', () => { img.style.background = '' }, { once: true })
}

// A stacked card's action button occupies only its exposed edge. Flights
// and previews measure the full piece of art, including the overhang.
export function cardSurface(face: Element) {
  return face.closest('.rootStack, [data-rig-stack="strip"], .site[data-copy-strip]')
    ? face.querySelector('.cardart, .cardback') ?? face : face
}
