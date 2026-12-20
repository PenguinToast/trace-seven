import type { LocalizedTitle } from '../i18n/slots.ts'
import { fullArt, showLoadedPrint } from './cardArt.ts'

// Animate the first visible image once. Upgrading an already-visible
// thumbnail to the original should only sharpen it.
function revealPrint(img: HTMLImageElement | null) {
  if (!img) return
  showLoadedPrint(img)
  const reveal = () => { img.dataset.printReady = '' }
  if (img.style.backgroundImage || img.naturalWidth) reveal()
  else img.addEventListener('load', reveal, { once: true })
}

export function CardPrint({ art, alt, className, reveal }: { art: string; alt?: LocalizedTitle; className?: string; reveal?: boolean }) {
  const src = fullArt(art)
  return <img key={src} className={className} ref={reveal ? revealPrint : showLoadedPrint} src={src} decoding="async" alt={alt ?? ''} />
}
