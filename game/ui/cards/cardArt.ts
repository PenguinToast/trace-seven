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
const thumbnails = new Map<string, string>()
const facesByArt = new Map<string, { id: string; face: number }>()
for (const card of Object.values(cards)) {
  const faces = [card, ...card.faces]
  for (const [i, face] of faces.entries()) {
    const hash = hashes[card.code]?.[i]
    const ref = { id: card.id, face: i }
    facesByArt.set(face.art, ref)
    if (hash) {
      const full = originalArtUrl(hash)
      rememberPrintSizes(face.art, full)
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
  if (thumb !== large) thumbnails.set(large, thumb)
}

export function fullArt(art: string) {
  return originals.get(art) ?? art
}

// A log mention can supply only the original URL. Always match the
// selected print and face, without looking up a hidden card by identity.
const loaded = new Set<string>()

export function rememberCardPrint(event: Event) {
  const img = event.target
  if (!(img instanceof HTMLImageElement)) return
  const thumb = img.getAttribute('src')
  if (thumb && originals.has(thumb) && img.currentSrc === img.src) loaded.add(thumb)
}

// A held mention can start the exact thumbnail before its preview opens.
// Let the browser reuse the preload for the image's background.
const pending = new Map<string, HTMLLinkElement>()
export function preparePrint(art: string) {
  const thumb = thumbnails.get(fullArt(art))
  if (!thumb || loaded.has(thumb)) return
  const current = pending.get(thumb)
  if (current) return current
  const link = document.createElement('link')
  link.rel = 'preload'
  link.as = 'image'
  link.href = thumb
  const done = () => { pending.delete(thumb); link.remove() }
  link.onload = () => { loaded.add(thumb); done() }
  link.onerror = done
  pending.set(thumb, link)
  document.head.append(link)
  return link
}

// Keep the original loading in parallel. Reveal whichever arrives first
// and let the original sharpen the same box without a second entrance.
export function showLoadedPrint(img: HTMLImageElement | null, reveal?: () => void) {
  if (!img) return
  if (img.complete && img.naturalWidth) return reveal?.()
  const src = img.getAttribute('src') ?? ''
  const thumb = thumbnails.get(src)
  const ready = () => { reveal?.(); reveal = undefined }
  img.addEventListener('load', () => { img.style.background = ''; ready() }, { once: true })
  if (!thumb) return
  // Most prints need only the CSS image request. The print picker also
  // needs a load notification to time its entrance on a cold thumbnail.
  const small = reveal && preparePrint(src)
  img.style.background = 'center / 100% 100% no-repeat url("' + thumb + '")'
  if (small) small.addEventListener('load', ready, { once: true })
  else ready()
}

// A stacked card's action button occupies only its exposed edge. Flights
// and previews measure the full piece of art, including the overhang.
export function cardSurface(face: Element) {
  return face.closest('.rootStack, [data-rig-stack="strip"], .site[data-copy-strip]')
    ? face.querySelector('.cardart, .cardback') ?? face : face
}
