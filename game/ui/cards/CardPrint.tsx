import type { LocalizedTitle } from '../i18n/slots.ts'
import { fullArt, showLoadedPrint } from './cardArt.ts'

export function CardPrint({ art, alt, className, reveal }: { art: string; alt?: LocalizedTitle; className?: string; reveal?: boolean }) {
  const src = fullArt(art)
  return <img key={src} className={className} ref={showLoadedPrint} src={src} decoding="async" alt={alt ?? ''}
    onLoad={reveal ? event => { event.currentTarget.dataset.printReady = '' } : undefined} />
}
